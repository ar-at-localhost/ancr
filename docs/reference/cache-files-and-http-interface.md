# Cache files and HTTP interface

**ancr** serves a standard Nix binary cache over HTTP and keeps cached copies on disk. This page
describes the cache directory layout and the HTTP routes exposed by the service. On NixOS, the
module points Nix at `http://localhost:<server.port>/store` and opens the configured port on the
firewall. The HTTP service has no authentication or encryption and is intended only for a trusted
local network. See [Security and network exposure](../operations/security-and-network-exposure.md)
for operational guidance.

## Cache directory layout

By default the cache lives in `/var/lib/ancr/store`, configured by `cache.store`. When the service
starts, it creates the directory and its `nar/` subdirectory and ensures that `nix-cache-info`
exists:

```text
/var/lib/ancr/store
├── nix-cache-info
├── <hash>.narinfo
└── nar
    └── <hash>-<name>.nar.xz
```

- `nix-cache-info` advertises the store directory, mass query support, and cache priority to Nix:

  ```text
  StoreDir: /nix/store
  WantMassQuery: 1
  Priority: 10
  ```

  It is created on startup if it does not already exist.
- `<hash>.narinfo` stores the Nix binary cache metadata for one cached store path. The hash is
  the 32-character Nix store path hash. The file uses the normal narinfo fields:

  ```text
  StorePath: /nix/store/<hash>-<name>
  URL: /store/nar/<hash>-<name>.nar.xz
  Compression: xz
  NarHash: sha256:<nar-hash>
  NarSize: <bytes>
  References: <reference-base-name> ...
  RegistrationTime: <unix-seconds>
  Deriver: <deriver-or-unknown-deriver>
  ```

  Optional `Sig:` lines are present when the source metadata includes signatures. Age-based
  cleanup uses `RegistrationTime`, falling back to the file modification time when the value is
  zero.
- `nar/<hash>-<name>.nar.xz` holds the xz-compressed NAR bytes for the store path. While writing a
  new NAR, the service creates a temporary `.nar.xz.tmp` file and renames it into place when the
  write finishes.

A path's narinfo and NAR files are written when **ancr** serves a path from the local Nix store or
receives a push, provided `cache.write` is enabled. With cache writing disabled, the directory can
still contain paths from earlier runs and those paths are served, but new copies are not saved.
Cleanup removes both the narinfo file and its NAR file.

## HTTP cache routes

Nix accesses the cache under `/store` on the configured `server.host` and `server.port`:

- `GET /store/nix-cache-info` returns the cache metadata file.
- `GET /store/<hash>.narinfo` returns the narinfo for a store path.
- `GET /store/nar/<hash>-<name>.nar.xz` returns the compressed NAR.

Requests are handled in this order:

1. If the requested file exists in the cache directory, it is returned directly.
2. If it is not cached, **ancr** looks for the store path in the local `/nix/store`. If found, the
   service generates the narinfo or NAR, optionally saves it to the cache, and returns it. This
   works for read-only peers too, without saving a new copy.
3. If the path is not in the local store, **ancr** asks online peers for the same `/store/...`
   path and returns the first successful response. Peer responses are not saved to the local cache.
4. If no source has the path, the service returns `404 Not Found`, allowing Nix to continue with
   its normal fallback behavior.

Generated NAR responses include an `x-ancr-nar-reuse` header set to `0` for a newly generated
stream or `1` when an in-memory stream is reused.

## Service API

The remaining routes support peer discovery, pushing, and cleanup. They are unauthenticated and
accept and return JSON unless noted otherwise.

### `GET /info`

Returns information about the server and its online peers. The `addr` field is the configured
`server.host:server.port` address for the server, and each peer `addr` is its discovered HTTP
address.

```json
{
  "alias": "desktop",
  "addr": "0.0.0.0:10001",
  "compression": { "algo": "xz", "level": "best" },
  "store": "/var/lib/ancr/store",
  "write": true,
  "peers": [
    {
      "id": "<peer-id>",
      "alias": "storage",
      "addr": "192.168.1.20:10001",
      "write": true
    }
  ]
}
```

### `GET /list`

Returns the hashes of paths currently present in the cache:

```json
{ "hashes": ["<hash>", "<hash>"] }
```

This route is available only when cache writing is enabled. A read-only peer returns
`412 Precondition Failed`. Pushing uses this list to skip paths the target already has.

### `POST /lock`

Claims a store path name before uploading it. Send the store path basename in the `x-ancr-name`
header, such as `<hash>-<name>`. The route returns `200 OK` and holds the lock when the path is not
yet cached and not already locked. It returns `409 Conflict` when the path already has a narinfo
file or is locked by another upload, and `400 Bad Request` when the header is invalid.

### `POST /push`

Uploads one path after it has been locked with `/lock`. The request uses:

- `x-ancr-name`: the store path basename, `<hash>-<name>`.
- `x-ancr-nar-info`: standard base64-encoded narinfo content.
- Request body: the raw xz-compressed NAR bytes.

A successful upload writes `<store>/<hash>.narinfo` and
`<store>/nar/<hash>-<name>.nar.xz` and returns `201 Created`. Missing or invalid headers return
`400 Bad Request`, an unlocked path returns `409 Conflict`, and write or body failures return
`500 Internal Server Error` after removing partial files.

### `POST /cleanup-list`

Returns the targets that a cleanup request would remove. Send a JSON object such as:

```json
{
  "path": "/nix/store/<hash>-<name>",
  "paths_older_than": "90days",
  "recursive": false
}
```

When `path` is non-empty, the route selects that cached path and includes its recorded references
when `recursive` is `true`. When `path` is empty, it selects cached paths older than
`paths_older_than`, which uses humantime duration notation and returns `400 Bad Request` when it
cannot be parsed. An uncached or invalid path produces an empty target list. The response is:

```json
{ "targets": ["<hash>-<name>", "<reference-base-name>"] }
```

### `POST /cleanup`

Deletes the requested cached paths. Send the list from `/cleanup-list`:

```json
{ "paths": ["<hash>-<name>"] }
```

The response is `application/x-ndjson` with one JSON object per line for each target:

```json
{"path":"<hash>-<name>","status":"Done","err":null}
```

A failed deletion uses `"status":"Failed"` and includes an error string in `err`. Deleting removes
the corresponding `<hash>.narinfo` and `nar/<hash>-<name>.nar.xz` files. No dependency check is
performed, so a path can be removed even if another cached path references it.
