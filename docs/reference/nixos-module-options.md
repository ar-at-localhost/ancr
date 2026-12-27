<!-- Generated from nix/nixos.nix by nix/options-doc.nix. Do not edit by hand. -->

# NixOS module options

This reference is generated from the **ancr** NixOS module. It lists the options under
`services.ancr`, including their types, defaults, and descriptions.

## services\.ancr\.enable



Whether to enable ancr Nix cache for homelabs…



*Type:*
boolean



*Default:*

```nix
false
```



*Example:*

```nix
true
```



## services\.ancr\.autoCleanup\.enable

Whether to enable Auto cleanup store\.



*Type:*
boolean



*Default:*

```nix
false
```



*Example:*

```nix
true
```



## services\.ancr\.autoCleanup\.package



` ancr ` package override
*Note*: Package must provide /bin/ancr - this is intentional constraint\.



*Type:*
package



*Default:*

```nix
<derivation ancr-0.6.0>
```



## services\.ancr\.autoCleanup\.olderThan



Delete paths older than the specified duration\.
Uses humantime format, e\.g\. 90days\.



*Type:*
string



*Default:*

```nix
"90days"
```



## services\.ancr\.autoCleanup\.schedule



When to run the job (systemd calendar expression)\.



*Type:*
string or list of string



*Default:*

```nix
"daily"
```



*Example:*

```nix
"weekly"
```



## services\.ancr\.autoCleanup\.server



Target server (defaults to localhost)



*Type:*
null or string



*Default:*

```nix
null
```



## services\.ancr\.autoPush\.enable



Whether to enable ancr Auto push cache…



*Type:*
boolean



*Default:*

```nix
false
```



*Example:*

```nix
true
```



## services\.ancr\.autoPush\.package



` ancr ` package override
*Note*: Package must provide /bin/ancr - this is intentional constraint\.



*Type:*
package



*Default:*

```nix
<derivation ancr-0.6.0>
```



## services\.ancr\.autoPush\.buildDeps



Whether to enable Push build deps as well\.



*Type:*
boolean



*Default:*

```nix
false
```



*Example:*

```nix
true
```



## services\.ancr\.autoPush\.defaultPath



Path to be pushed by default\.



*Type:*
null or string



*Default:*

```nix
"/run/current-system"
```



## services\.ancr\.autoPush\.extraPaths



Additional paths to push

You can specify them as text, where each line is a store path\.
You can also specify a package that, when executed, returns text
in the shape described above\.



*Type:*
string or package



*Default:*

```nix
""
```



## services\.ancr\.autoPush\.gcroots



Whether to enable Push all gcroots\.



*Type:*
boolean



*Default:*

```nix
false
```



*Example:*

```nix
true
```



## services\.ancr\.autoPush\.schedule



When to run the job (systemd calendar expression)\.



*Type:*
string or list of string



*Default:*

```nix
"daily"
```



*Example:*

```nix
"weekly"
```



## services\.ancr\.autoPush\.server



Target server (defaults to localhost)



*Type:*
null or string



*Default:*

```nix
null
```



## services\.ancr\.config



Configuration (written to /etc/ancr\.toml)



*Type:*
TOML value



*Default:*

```nix
{ }
```


