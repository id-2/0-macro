import { SettingsSection } from '@app/features/settings/primitives';
import { t } from '@app/lib/i18n';
import { toast } from '@core/component/Toast/Toast';
import { fireAndForget } from '@core/util/fireAndForget';
import UploadIcon from '@icon/system/regular/upload-simple.svg';
import { Button, TextField } from '@ui';
import { createSignal } from 'solid-js';
import { BotPicture } from '../components/bot-picture';
import { SaveForm } from '../components/save-form';
import type { Outcome } from '../context/bot-profile-context';
import { normalizeHandle } from '../core/profile-bot';
import type { ProfileTabProps } from '../views/shared/tabs';

function identityFailure(outcome: Extract<Outcome, { ok: false }>): string {
  if (outcome.status === 409) return t('botProfile.handleTaken');
  if (outcome.handleReserved) return t('botProfile.handleReserved');
  return t('botProfile.saveFailed');
}

/** The bot's name, tag and picture. */
export function IdentityForm(props: ProfileTabProps) {
  // Undefined follows what is saved, so a change made elsewhere shows.
  const [nameDraft, setName] = createSignal<string>();
  const [handleDraft, setHandle] = createSignal<string>();
  const [pictureDraft, setPicture] = createSignal<string>();
  const [uploading, setUploading] = createSignal(false);
  const name = () => nameDraft() ?? props.bot.name;
  const handle = () => handleDraft() ?? props.bot.handle;
  const picture = () => pictureDraft() ?? props.bot.avatarUrl;
  const dirty = () =>
    name() !== props.bot.name ||
    handle() !== props.bot.handle ||
    picture() !== props.bot.avatarUrl;
  let fileInput: HTMLInputElement | undefined;

  const upload = async (file: File | undefined) => {
    if (!file || uploading()) return;
    setUploading(true);
    try {
      setPicture(await props.source.uploadPicture(file));
    } catch {
      toast.failure(t('botProfile.uploadFailed'));
    } finally {
      setUploading(false);
      if (fileInput) fileInput.value = '';
    }
  };

  return (
    <SettingsSection title={t('botProfile.identity')}>
      <SaveForm
        label={t('botProfile.identity')}
        dirty={dirty() && !!name().trim() && !!handle() && !uploading()}
        save={() =>
          props.source.saveIdentity({
            name: name().trim(),
            handle: handle(),
            avatarUrl: picture(),
          })
        }
        failure={identityFailure}
        onSaved={() => {
          setName(undefined);
          setHandle(undefined);
          setPicture(undefined);
        }}
      >
        {(saving) => (
          <>
            <div class="flex min-w-0 items-center gap-3">
              <span class="block size-12 shrink-0">
                <BotPicture
                  id={props.bot.id}
                  name={name()}
                  avatarUrl={picture()}
                />
              </span>
              <input
                ref={fileInput}
                type="file"
                accept="image/*"
                class="hidden"
                aria-label={t('botProfile.picture')}
                onChange={(event) =>
                  fireAndForget(
                    upload(event.currentTarget.files?.[0]),
                    'bot-profile'
                  )
                }
              />
              <Button
                type="button"
                variant="secondary"
                size="sm"
                disabled={saving() || uploading()}
                onClick={() => fileInput?.click()}
              >
                <UploadIcon class="size-3 touch:size-6 shrink-0 pointer-events-none" />
                {uploading()
                  ? t('botProfile.uploading')
                  : t('botProfile.uploadPicture')}
              </Button>
            </div>
            <div class="grid min-w-0 grid-cols-1 gap-3 @min-[440px]:grid-cols-2">
              <TextField
                class="content-start"
                value={name()}
                onChange={setName}
                disabled={saving()}
              >
                <TextField.Label>{t('botProfile.name')}</TextField.Label>
                <TextField.Input />
              </TextField>
              <TextField
                value={handle()}
                onChange={(value: string) => setHandle(normalizeHandle(value))}
                disabled={saving()}
              >
                <TextField.Label>{t('botProfile.handle')}</TextField.Label>
                <TextField.Input autocapitalize="off" spellcheck={false} />
                <TextField.Description>
                  {t('botProfile.handleHint')}
                </TextField.Description>
              </TextField>
            </div>
          </>
        )}
      </SaveForm>
    </SettingsSection>
  );
}
