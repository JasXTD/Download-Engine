use hyper::HeaderMap;

/// Return a single text field. Repeated values are ambiguous even when identical.
pub(crate) fn single_header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let mut values = headers.get_all(name).iter();
    let value = values.next()?.to_str().ok()?;
    values.next().is_none().then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use hyper::header::HeaderValue;

    #[test]
    fn only_one_readable_header_is_accepted() {
        let mut headers = HeaderMap::new();
        assert_eq!(single_header(&headers, "host"), None);
        headers.insert("host", HeaderValue::from_static("localhost"));
        assert_eq!(single_header(&headers, "host"), Some("localhost"));
        headers.append("host", HeaderValue::from_static("localhost"));
        assert_eq!(single_header(&headers, "host"), None);
        headers.insert("host", HeaderValue::from_bytes(b"\xff").unwrap());
        assert_eq!(single_header(&headers, "host"), None);
    }
}
