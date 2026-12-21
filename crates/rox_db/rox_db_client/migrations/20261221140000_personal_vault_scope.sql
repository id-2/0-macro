SET LOCAL lock_timeout = '5s';
SET LOCAL statement_timeout = '30s';

-- Allow deterministic personal password vaults (UUIDv5 derived from user_id)
-- alongside team-scoped password vaults while preserving team-delete and
-- member-departure cleanup via explicit triggers.
ALTER TABLE password_item_entities
    DROP CONSTRAINT IF EXISTS password_item_entities_team_id_fkey;
ALTER TABLE password_folders
    DROP CONSTRAINT IF EXISTS password_folders_team_id_fkey;
ALTER TABLE password_write_intents
    DROP CONSTRAINT IF EXISTS password_write_intents_team_id_fkey;
ALTER TABLE password_import_activity
    DROP CONSTRAINT IF EXISTS password_import_activity_team_id_fkey;
ALTER TABLE password_vault_setup
    DROP CONSTRAINT IF EXISTS password_vault_setup_team_id_fkey;
ALTER TABLE password_agent_credential_requests
    DROP CONSTRAINT IF EXISTS password_agent_credential_requests_team_id_fkey;
ALTER TABLE password_item_favorites
    DROP CONSTRAINT IF EXISTS password_item_favorites_user_id_team_id_fkey;

CREATE OR REPLACE FUNCTION password_item_seed_favorite() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF EXISTS (SELECT 1 FROM team WHERE id = NEW.team_id) THEN
        INSERT INTO password_item_favorites(team_id, item_id, user_id)
        SELECT NEW.team_id, NEW.id, membership.user_id FROM team_user membership
        WHERE membership.team_id = NEW.team_id AND membership.user_id = NEW.user_id
        FOR KEY SHARE OF membership
        ON CONFLICT DO NOTHING;
    ELSE
        INSERT INTO password_item_favorites(team_id, item_id, user_id)
        SELECT NEW.team_id, NEW.id, profile.id FROM "User" profile
        WHERE profile.id = NEW.user_id AND NOT profile."isAgent"
        ON CONFLICT DO NOTHING;
    END IF;
    RETURN NEW;
END $$;

CREATE OR REPLACE FUNCTION password_cleanup_deleted_team() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    DELETE FROM password_item_entities WHERE team_id = OLD.id;
    DELETE FROM password_folders WHERE team_id = OLD.id;
    DELETE FROM password_write_intents WHERE team_id = OLD.id;
    DELETE FROM password_import_activity WHERE team_id = OLD.id;
    DELETE FROM password_vault_setup WHERE team_id = OLD.id;
    DELETE FROM password_agent_credential_requests WHERE team_id = OLD.id;
    RETURN OLD;
END $$;

DROP TRIGGER IF EXISTS password_cleanup_deleted_team ON team;
CREATE TRIGGER password_cleanup_deleted_team
    AFTER DELETE ON team
    FOR EACH ROW
    EXECUTE FUNCTION password_cleanup_deleted_team();

CREATE OR REPLACE FUNCTION password_cleanup_removed_team_member_favorites() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    DELETE FROM password_item_favorites
    WHERE team_id = OLD.team_id AND user_id = OLD.user_id;
    RETURN OLD;
END $$;

DROP TRIGGER IF EXISTS password_cleanup_removed_team_member_favorites ON team_user;
CREATE TRIGGER password_cleanup_removed_team_member_favorites
    AFTER DELETE ON team_user
    FOR EACH ROW
    EXECUTE FUNCTION password_cleanup_removed_team_member_favorites();
