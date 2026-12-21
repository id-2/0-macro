use rox_kms::FakeKms;

use super::*;

const KEY: &str = "arn:aws:kms:us-east-1:000000000000:key/browser-logins";

fn site(host: &str) -> Site {
    Site::parse(host).unwrap()
}

#[tokio::test]
async fn a_login_opens_only_for_the_bot_and_site_it_was_sealed_for() {
    let cipher = KmsLoginCipher::writer(FakeKms::new(), KEY.parse().unwrap());
    let bot: BotId = "00000000-0000-0000-0000-000000000001".parse().unwrap();
    let other: BotId = "00000000-0000-0000-0000-000000000002".parse().unwrap();
    // Larger than KMS encrypts directly.
    let login = LoginSecret::new(b"top-secret".repeat(2_000));

    let sealed = cipher
        .seal(bot, &site("example.com"), &login)
        .await
        .unwrap();
    assert!(
        !sealed
            .ciphertext
            .windows(10)
            .any(|part| part == b"top-secret")
    );
    assert_eq!(sealed.kms_key_id, KEY);

    let opened = cipher
        .open(bot, &site("example.com"), &sealed)
        .await
        .unwrap();
    assert_eq!(opened.expose(), login.expose());
    assert!(
        cipher
            .open(other, &site("example.com"), &sealed)
            .await
            .is_err()
    );
    assert!(
        cipher
            .open(bot, &site("example.org"), &sealed)
            .await
            .is_err()
    );
}
