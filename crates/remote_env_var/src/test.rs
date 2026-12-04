use super::*;

rox_env_var::env_var! {
    #[derive(Debug)]
    struct TestSecretName;
}

#[test]
fn local_secrets_are_direct_without_a_source_override() {
    assert!(uses_direct_secrets(Environment::Local, || None));
    assert!(uses_direct_secrets(Environment::Local, || Some(
        OsString::from("remote")
    )));
}

#[test]
fn nonlocal_secrets_require_the_exact_direct_override() {
    for environment in [Environment::Production, Environment::Develop] {
        assert!(uses_direct_secrets(environment, || Some(OsString::from("direct"))));
        for source in [None, Some(""), Some("remote"), Some("DIRECT"), Some("direct ")] {
            assert!(!uses_direct_secrets(environment, || source.map(OsString::from)));
        }
    }
}

#[test]
fn local_or_remote_secret_deserializes_rox_env_var_as_local() {
    let secret = serde_json::from_str::<LocalOrRemoteSecret<TestSecretName>>(r#""secret-name""#)
        .expect("secret should deserialize");

    match secret {
        LocalOrRemoteSecret::Local(value) => assert_eq!(value.as_ref(), "secret-name"),
        LocalOrRemoteSecret::Remote(_) => panic!("deserialized value should be local"),
    }
}

#[test]
fn optional_local_or_remote_secret_deserializes_some_rox_env_var_as_local() {
    let secret =
        serde_json::from_str::<OptionalLocalOrRemoteSecret<TestSecretName>>(r#""secret-name""#)
            .expect("secret should deserialize");

    let Some(LocalOrRemoteSecret::Local(value)) = secret.0 else {
        panic!("deserialized value should be some local secret");
    };

    assert_eq!(value.as_ref(), "secret-name");
}

#[test]
fn optional_local_or_remote_secret_deserializes_null_as_none() {
    let secret = serde_json::from_str::<OptionalLocalOrRemoteSecret<TestSecretName>>("null")
        .expect("secret should deserialize");

    assert!(secret.0.is_none());
}
