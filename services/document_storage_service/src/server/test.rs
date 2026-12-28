use super::webhook_endpoint_scheme_policy;
use public_address::AddressPolicy;

#[test]
fn webhooks_reach_local_addresses_only_where_user_hosts_may() {
    let public = webhook_endpoint_scheme_policy(AddressPolicy::PublicOnly);
    assert!(!public.allows_local_addresses());
    assert!(!public.allows("http"));
    assert!(webhook_endpoint_scheme_policy(AddressPolicy::AnyAddress).allows_local_addresses());
}
