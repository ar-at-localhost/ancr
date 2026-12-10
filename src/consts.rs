pub enum AncrHeaders {
  Query,
}

impl AncrHeaders {
  pub fn to_str(&self) -> &str {
    match self {
      AncrHeaders::Query => "x-ancr-query",
    }
  }
}
