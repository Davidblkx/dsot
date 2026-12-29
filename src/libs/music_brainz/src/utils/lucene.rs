/// Escape a value for use in a Lucene query.
///
/// Backslashes are escaped first so escape sequences introduced for other
/// Lucene special characters are not double-escaped.
pub fn escape_value(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('+', "\\+")
        .replace('-', "\\-")
        .replace("&&", "\\&&")
        .replace("||", "\\||")
        .replace('!', "\\!")
        .replace('(', "\\(")
        .replace(')', "\\)")
        .replace('{', "\\{")
        .replace('}', "\\}")
        .replace('[', "\\[")
        .replace(']', "\\]")
        .replace('^', "\\^")
        .replace('"', "\\\"")
        .replace('~', "\\~")
        .replace('*', "\\*")
        .replace('?', "\\?")
        .replace(':', "\\:")
        .replace('/', "\\/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_special_characters_without_double_escaping() {
        assert_eq!(escape_value("AC/DC"), "AC\\/DC");
        assert_eq!(escape_value("a+b-c:d"), "a\\+b\\-c\\:d");
        assert_eq!(escape_value("foo\\bar"), "foo\\\\bar");
        assert_eq!(escape_value("Pink Floyd"), "Pink Floyd");
    }
}
