SET LOCAL lock_timeout = '3s';

-- Owner commands enqueue first notifications in the shared domain outbox.
ALTER TABLE domain_outbox ADD COLUMN available_at timestamptz NOT NULL DEFAULT now();
CREATE INDEX domain_outbox_team_invite_ready ON domain_outbox (available_at, id)
    WHERE event_type = 'team.invite.notification' AND published_at IS NULL;

-- A credential writer may have passed authorization before the archive took
-- the team lock. Fence those late writes, including on already archived teams.
CREATE FUNCTION owner_guard_archived_team_credential() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    workspace uuid;
BEGIN
    CASE TG_TABLE_NAME
        WHEN 'UserApiKey' THEN
            SELECT team_id INTO workspace FROM team_agents WHERE user_id = NEW.user_id;
        WHEN 'agent_repo_clone_tokens' THEN
            SELECT team_id INTO workspace FROM agent_repos WHERE agent_user_id = NEW.agent_user_id;
        ELSE
            workspace := NEW.team_id;
    END CASE;

    IF workspace IS NOT NULL THEN
        -- An updater may hold the credential row first. Fail rather than wait
        -- for an archive that is holding the team and withdrawing credentials.
        PERFORM 1 FROM team WHERE id = workspace AND archived_at IS NULL FOR KEY SHARE NOWAIT;
        IF NOT FOUND THEN
            RAISE EXCEPTION 'inactive team credential' USING ERRCODE = '23514';
        END IF;
    END IF;
    RETURN NEW;
END;
$$;

CREATE TRIGGER owner_guard_archived_bot BEFORE INSERT OR UPDATE OF team_id, deleted_at ON bots
    FOR EACH ROW WHEN (NEW.team_id IS NOT NULL AND NEW.deleted_at IS NULL)
    EXECUTE FUNCTION owner_guard_archived_team_credential();
CREATE TRIGGER owner_guard_archived_agent BEFORE INSERT OR UPDATE OF team_id ON team_agents
    FOR EACH ROW EXECUTE FUNCTION owner_guard_archived_team_credential();
CREATE TRIGGER owner_guard_archived_agent_repo BEFORE INSERT OR UPDATE OF team_id, token_hash ON agent_repos
    FOR EACH ROW EXECUTE FUNCTION owner_guard_archived_team_credential();
CREATE TRIGGER owner_guard_archived_agent_repo_clone BEFORE INSERT ON agent_repo_clone_tokens
    FOR EACH ROW EXECUTE FUNCTION owner_guard_archived_team_credential();
CREATE TRIGGER owner_guard_archived_agent_api_key BEFORE INSERT OR UPDATE OF user_id ON "UserApiKey"
    FOR EACH ROW EXECUTE FUNCTION owner_guard_archived_team_credential();
