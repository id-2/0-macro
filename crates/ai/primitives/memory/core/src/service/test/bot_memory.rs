use super::*;
use crate::bot_memory::{BotMemoryRepo, BotMemoryService};
use bot_id::BotId;

/// One agent's stored entries beside the shared fake's general memory.
#[derive(Clone, Default)]
struct BotRepo {
    general: Repo,
    entries: Arc<Mutex<Vec<BotMemoryEntry>>>,
}

impl MemoryRepo for BotRepo {
    async fn save_memory(&self, memory: &Memory, user: RoxUserIdStr<'_>) -> Result<Uuid> {
        self.general.save_memory(memory, user).await
    }
    async fn get_latest_memory(&self, user: RoxUserIdStr<'_>) -> Result<Option<MemoryRecord>> {
        self.general.get_latest_memory(user).await
    }
    async fn get_memory_by_id(&self, user: RoxUserIdStr<'_>, id: Uuid) -> Result<Memory> {
        self.general.get_memory_by_id(user, id).await
    }
}

impl ComposedMemoryRepo for BotRepo {
    async fn enroll(&self, user: &RoxUserIdStr<'_>) -> Result<()> {
        self.general.enroll(user).await
    }
    async fn claim_refresh(&self, yesterday: NaiveDate) -> Result<Option<RefreshClaim>> {
        self.general.claim_refresh(yesterday).await
    }
    async fn release_refresh(&self, claim: &RefreshClaim) -> Result<()> {
        self.general.release_refresh(claim).await
    }
    async fn retry_refresh(&self, claim: &RefreshClaim, after: Duration) -> Result<()> {
        self.general.retry_refresh(claim, after).await
    }
    async fn staged(&self, user: &RoxUserIdStr<'_>, date: NaiveDate) -> Result<StagedPieces> {
        self.general.staged(user, date).await
    }
    async fn stage(&self, user: &RoxUserIdStr<'_>, date: NaiveDate, piece: &Piece) -> Result<()> {
        self.general.stage(user, date, piece).await
    }
    async fn latest_activity(&self, user: &RoxUserIdStr<'_>) -> Result<Vec<Activity>> {
        self.general.latest_activity(user).await
    }
    async fn explicit(&self, user: &RoxUserIdStr<'_>) -> Result<ExplicitMemory> {
        self.general.explicit(user).await
    }
    async fn save_explicit(
        &self,
        user: &RoxUserIdStr<'_>,
        expected: i64,
        content: &str,
        edit: &MemoryEdit,
    ) -> Result<ExplicitMemory> {
        self.general
            .save_explicit(user, expected, content, edit)
            .await
    }
    async fn check_import_run(&self, user: &RoxUserIdStr<'_>, run_id: Uuid) -> Result<()> {
        self.general.check_import_run(user, run_id).await
    }
    async fn save_import(
        &self,
        user: &RoxUserIdStr<'_>,
        run_id: Uuid,
        expected: i64,
        content: &str,
        appended: usize,
    ) -> Result<()> {
        self.general
            .save_import(user, run_id, expected, content, appended)
            .await
    }
    async fn snapshot(&self, user: &RoxUserIdStr<'_>, since: NaiveDate) -> Result<MemorySnapshot> {
        self.general.snapshot(user, since).await
    }
    async fn save_generation(
        &self,
        user: &RoxUserIdStr<'_>,
        expected: i64,
        date: NaiveDate,
        profile: Option<&str>,
        activity: &[Activity],
        teams: &[Uuid],
    ) -> Result<()> {
        self.general
            .save_generation(user, expected, date, profile, activity, teams)
            .await
    }
    async fn profiles(&self, users: &[String]) -> Result<Vec<(String, String)>> {
        self.general.profiles(users).await
    }
    async fn activity(
        &self,
        user: &RoxUserIdStr<'_>,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Result<Vec<Activity>> {
        self.general.activity(user, start, end).await
    }
}

impl BotMemoryRepo for BotRepo {
    async fn bot_entries(
        &self,
        _: &RoxUserIdStr<'_>,
        _: BotId,
    ) -> Result<Option<Vec<BotMemoryEntry>>> {
        Ok(Some(self.entries.lock().unwrap().clone()))
    }
    async fn add_bot_entry(
        &self,
        _: &RoxUserIdStr<'_>,
        _: BotId,
        content: &str,
        source: Option<Uuid>,
    ) -> Result<BotMemoryEntry> {
        let entry = BotMemoryEntry {
            id: Uuid::now_v7(),
            content: content.to_owned(),
            source_session_id: source,
            created_at: Utc::now(),
            updated_at: Utc::now(),
        };
        self.entries.lock().unwrap().push(entry.clone());
        Ok(entry)
    }
    async fn replace_bot_entry(
        &self,
        _: &RoxUserIdStr<'_>,
        _: Option<BotId>,
        id: Uuid,
        content: &str,
        _: Option<Uuid>,
    ) -> Result<BotMemoryEntry> {
        let mut entries = self.entries.lock().unwrap();
        let entry = entries
            .iter_mut()
            .find(|entry| entry.id == id)
            .ok_or(MemoryError::EntryNotFound)?;
        entry.content = content.to_owned();
        Ok(entry.clone())
    }
    async fn delete_bot_entry(
        &self,
        _: &RoxUserIdStr<'_>,
        _: Option<BotId>,
        id: Uuid,
    ) -> Result<()> {
        self.entries.lock().unwrap().retain(|entry| entry.id != id);
        Ok(())
    }
    async fn delete_all_for_bot(&self, _: &RoxUserIdStr<'_>, _: BotId) -> Result<u64> {
        unimplemented!("not reached through the service")
    }
}

fn service(repo: &BotRepo, judge: Arc<Judge>) -> MemoryServiceImpl<BotRepo> {
    MemoryServiceImpl::new(
        repo.clone(),
        Arc::new(Generator::default()),
        judge,
        no_teams(),
        active(),
    )
}

fn owner() -> RoxUserIdStr<'static> {
    RoxUserIdStr::parse_from_str("macro|owner@example.com").unwrap()
}

#[tokio::test]
async fn an_agent_edits_its_own_memory_by_line_at_the_revision_it_read() {
    let repo = BotRepo::default();
    let judge = Arc::new(Judge::default());
    let service = service(&repo, judge.clone());
    let session = Uuid::now_v7();
    let empty = service.bot_document(&owner(), BotId::TEST_A).await.unwrap();

    let first = service
        .update_bot_document(
            owner(),
            BotId::TEST_A,
            Some(session),
            empty.revision,
            &MemoryEdit::Insert {
                line: 1,
                content: "Reports go out on Fridays".into(),
            },
        )
        .await
        .unwrap();
    assert_eq!(first.content, "Reports go out on Fridays");
    assert_eq!(
        repo.entries.lock().unwrap()[0].source_session_id,
        Some(session)
    );

    let second = service
        .update_bot_document(
            owner(),
            BotId::TEST_A,
            Some(session),
            first.revision,
            &MemoryEdit::Insert {
                line: 2,
                content: "The client prefers calls".into(),
            },
        )
        .await
        .unwrap();
    let deleted = service
        .update_bot_document(
            owner(),
            BotId::TEST_A,
            Some(session),
            second.revision,
            &MemoryEdit::Delete { line: 1 },
        )
        .await
        .unwrap();
    assert_eq!(deleted.content, "The client prefers calls");

    // Line 1 now means the other entry, so the replayed deletion is refused.
    let replayed = service
        .update_bot_document(
            owner(),
            BotId::TEST_A,
            Some(session),
            second.revision,
            &MemoryEdit::Delete { line: 1 },
        )
        .await;
    assert!(matches!(replayed, Err(MemoryError::Conflict)));
    assert_eq!(repo.entries.lock().unwrap().len(), 1);
    assert_eq!(
        *judge.kinds.lock().unwrap(),
        [MemoryKind::Bot, MemoryKind::Bot]
    );
    assert_eq!(repo.general.0.lock().unwrap().writes, 0);
}

#[tokio::test]
async fn an_entry_that_fails_privacy_review_is_not_saved_but_can_be_deleted() {
    let repo = BotRepo::default();
    let saved = repo
        .add_bot_entry(&owner(), BotId::TEST_A, "Old note", None)
        .await
        .unwrap();
    let service = service(&repo, rejecting());

    assert!(matches!(
        service
            .remember(owner(), BotId::TEST_A, "sensitive", None)
            .await,
        Err(MemoryError::Rejected(_))
    ));
    assert!(matches!(
        service
            .replace_entry(owner(), None, saved.id, "sensitive", None)
            .await,
        Err(MemoryError::Rejected(_))
    ));
    assert_eq!(*repo.entries.lock().unwrap(), [saved.clone()]);

    service
        .delete_entry(&owner(), None, saved.id)
        .await
        .unwrap();
    assert!(repo.entries.lock().unwrap().is_empty());
}

#[tokio::test]
async fn an_entry_is_one_nonempty_line() {
    let repo = BotRepo::default();
    let service = service(&repo, Arc::new(Judge::default()));

    for content in ["", "  ", "one\ntwo"] {
        assert!(matches!(
            service
                .remember(owner(), BotId::TEST_A, content, None)
                .await,
            Err(MemoryError::InvalidContent)
        ));
    }
    assert!(repo.entries.lock().unwrap().is_empty());
}
