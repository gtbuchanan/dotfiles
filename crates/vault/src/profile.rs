//! What tells one service's vault item from another's.

/// One service whose address and token live in a vault item.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub name: &'static str,
    /// The search term: a loose prefilter that bw matches against names and
    /// URIs, narrowed afterwards by the fields.
    pub query: String,
    /// The custom field holding the token.
    pub token_field: &'static str,
    /// The custom field naming the instance, for a service reached at more
    /// than one address.
    pub instance_field: Option<&'static str>,
}
