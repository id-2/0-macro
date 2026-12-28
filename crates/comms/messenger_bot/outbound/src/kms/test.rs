use super::*;
use rox_kms::FakeKms;

#[tokio::test]
async fn a_token_opens_only_for_its_account_and_messenger() {
    let cipher = KmsTokenCipher::new(
        FakeKms::new(),
        KmsKeyId::new("alias/test".to_owned()).unwrap(),
    );
    let account = Uuid::now_v7();
    let sealed = cipher
        .seal(
            account,
            ExternalChatProvider::Telegram,
            SecretString::new("7:token".to_owned()),
        )
        .await
        .unwrap();
    let opened = cipher
        .open(account, ExternalChatProvider::Telegram, &sealed)
        .await
        .unwrap();
    assert_eq!(opened.expose(), "7:token");
    assert!(
        cipher
            .open(Uuid::now_v7(), ExternalChatProvider::Telegram, &sealed)
            .await
            .is_err()
    );
    assert!(
        cipher
            .open(account, ExternalChatProvider::Max, &sealed)
            .await
            .is_err()
    );
}
