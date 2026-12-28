use super::*;

#[test]
fn only_public_https_addresses_are_requested() {
    let web = PublicWeb::new(Vec::new()).unwrap();
    assert!(web.check("https://chat.example.com/bot/v1").is_ok());
    for refused in [
        "http://chat.example.com",
        "https://localhost/x",
        "https://127.0.0.1/x",
        "https://10.0.0.8/x",
        "https://[::1]/x",
        "https://user:password@chat.example.com",
        "file:///etc/passwd",
        "chat.example.com",
    ] {
        assert!(web.check(refused).is_err(), "{refused}");
    }
}

#[tokio::test]
async fn a_name_of_a_private_address_is_not_connected_to() {
    let web = PublicWeb::new(Vec::new()).unwrap();
    let request = web.client().get("http://localhost:1/");
    let error = send(request).await.unwrap_err();
    assert_eq!(*error.current_context(), BotError::Unreachable);
}
