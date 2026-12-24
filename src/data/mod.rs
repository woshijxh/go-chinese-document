mod docs;

pub use docs::{ENTRIES, GO_VERSION, SOURCE_COMMIT};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Func,
    Method,
    Type,
    Const,
    Var,
    Builtin,
    Package,
    Field,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Container {
    None,
    Slice,
    Array,
    Map,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypeRef {
    pub pkg: &'static str,
    pub name: &'static str,
    pub ptr: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub key: &'static str,
    pub kind: Kind,
    pub sig: &'static str,
    pub doc: &'static str,
    pub examples: &'static [&'static str],
    pub pkg: &'static str,
    pub recv: &'static str,
    pub name: &'static str,
    pub results: &'static [TypeRef],
    pub var_type: Option<TypeRef>,
    pub container: Container,
    pub container_depth: u8,
    pub url: &'static str,
    pub license: &'static str,
}

pub fn find(pkg: &str, recv: &str, name: &str) -> Option<&'static Entry> {
    let key = format!("{pkg}|{recv}|{name}");
    ENTRIES
        .binary_search_by(|entry| entry.key.cmp(key.as_str()))
        .ok()
        .map(|index| &ENTRIES[index])
}

pub fn find_key(key: &str) -> Option<&'static Entry> {
    ENTRIES
        .binary_search_by(|entry| entry.key.cmp(key))
        .ok()
        .map(|index| &ENTRIES[index])
}

pub fn container_depth(entry: &Entry) -> u8 {
    if entry.container_depth != 0 {
        entry.container_depth
    } else if entry.container != Container::None {
        1
    } else {
        0
    }
}

pub fn builtin(name: &str) -> Option<&'static Entry> {
    find("builtin", "", name)
}

pub fn package(pkg: &str) -> Option<&'static Entry> {
    find(pkg, "", "")
}

pub fn package_name(pkg: &str) -> Option<&'static str> {
    package(pkg).map(|entry| entry.name).filter(|name| !name.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_name_is_none_when_missing_or_unnamed() {
        assert_eq!(package_name("does.not/exist"), None);
        assert_eq!(package_name("github.com/gin-gonic/gin"), None);
    }

    #[test]
    fn package_name_reads_the_declared_go_package_name() {
        assert_eq!(package_name("github.com/redis/go-redis/v9"), Some("redis"));
        assert_eq!(package_name("go.laravel.com"), Some("laravel"));
    }

    #[test]
    fn finds_package_symbols() {
        let value = find("fmt", "", "Println").expect("missing fmt.Println");
        assert_eq!(value.kind, Kind::Func);
        assert!(value.doc.contains("写入标准输出"), "doc: {}", value.doc);
        assert!(find("net/http", "Client", "Get").is_some());
        assert!(find("net/http", "", "MethodGet").is_some());
        assert!(find("sync/atomic", "Pointer", "Load").is_some());
    }

    #[test]
    fn finds_builtins_and_interface_methods() {
        assert!(builtin("append").is_some());
        assert!(find("builtin", "error", "Error").is_some());
    }

    #[test]
    fn finds_packages_and_fields() {
        let package = package("fmt").expect("missing fmt package");
        assert_eq!(package.kind, Kind::Package);
        let field = find("net/http", "Response", "StatusCode").expect("missing Response.StatusCode");
        assert_eq!(field.kind, Kind::Field);
        assert!(field.doc.contains("例如 200"), "doc: {}", field.doc);
    }

    #[test]
    fn finds_framework_symbols() {
        let laravel = find("go.laravel.com", "", "New").expect("missing laravel.New");
        assert!(laravel.doc.contains("构建"), "doc: {}", laravel.doc);
        let goravel = find(
            "github.com/goravel/framework/contracts/http",
            "ContextRequest",
            "Abort",
        )
        .expect("missing Goravel ContextRequest.Abort");
        assert!(goravel.doc.contains("请求"), "doc: {}", goravel.doc);
    }

    #[test]
    fn unknown_symbols_return_none() {
        assert!(find("fmt", "", "NoSuchSymbol").is_none());
        assert!(builtin("no-such-builtin").is_none());
    }

    #[test]
    fn finds_entries_by_key_and_reads_container_depth() {
        assert_eq!(find_key("fmt||Println").map(|entry| entry.name), Some("Println"));
        assert!(find_key("fmt||NoSuchSymbol").is_none());
        let extensions = find("crypto/x509", "Certificate", "Extensions").expect("Extensions");
        assert_eq!(container_depth(extensions), 1);
        let chains = find("crypto/tls", "ConnectionState", "VerifiedChains").expect("VerifiedChains");
        assert_eq!(container_depth(chains), 2);
    }
}
