pub fn store_path_parts(path: String, ext: String) -> Option<(String, String)> {
  const ALPHA_NUMERIC: &str = "0123456789abcdefghijklmnopqrstuvwxyz";
  let p = path.as_str();

  let segment = p.strip_prefix("/nix/store/").unwrap_or(p);
  let fullname = segment.strip_suffix(ext.as_str()).unwrap_or(segment);
  let hash = fullname.split('-').nth(0).unwrap_or("");
  let name = fullname.split('-').nth(1).unwrap_or("");

  if name.len() >= 1 && hash.len() == 32 && hash.chars().all(|c| ALPHA_NUMERIC.contains(c)) {
    Some((String::from(fullname), String::from(hash)))
  } else {
    None
  }
}
