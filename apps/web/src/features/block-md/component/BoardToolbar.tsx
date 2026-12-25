import { t } from '@app/lib/i18n';
import { isTouchDevice } from '@core/mobile/isTouchDevice';
import { fireAndForget } from '@core/util/fireAndForget';
import FlowArrow from '@icon/system/regular/arrow-bend-up-right.svg';
import NestedBoard from '@icon/system/regular/frame-corners.svg';
import ImageIcon from '@icon/system/regular/image.svg';
import SectionIcon from '@icon/system/regular/selection-plus.svg';
import Close from '@icon/system/regular/x.svg';
import { Button, Dialog, Panel } from '@ui';
import { ResultAsync } from 'neverthrow';
import { createSignal, Match, Show, Switch } from 'solid-js';
import type {
  BoardEditor,
  BoardHost,
  BoardImage,
  PickedFile,
} from '../primitives/create-board-editor';
import { MAX_BOARD_ELEMENTS } from './board-elements';

const IMAGE_SIDE = 320;

async function imageSize(url: string) {
  const image = new Image();
  image.src = url;
  // An image that cannot be measured gets the default frame.
  const decoded = await ResultAsync.fromPromise(
    image.decode(),
    () => undefined
  );
  const width = decoded.isOk() ? image.naturalWidth : 0;
  const height = decoded.isOk() ? image.naturalHeight : 0;
  if (!width || !height) return { width: IMAGE_SIDE, height: IMAGE_SIDE };
  const scale = Math.min(1, IMAGE_SIDE / Math.max(width, height));
  const side = (value: number) => Math.max(64, Math.round(value * scale));
  return { width: side(width), height: side(height) };
}

export function BoardToolbar(props: { editor: BoardEditor; host: BoardHost }) {
  const [picking, setPicking] = createSignal<'image' | 'reference'>();
  const [uploading, setUploading] = createSignal(false);
  const [failed, setFailed] = createSignal(false);
  let input: HTMLInputElement | undefined;

  async function addImage(
    source: BoardImage['source'],
    file: string,
    alt: string,
    // Where the board is looking now: it may be closed once the file is here.
    center = props.editor.center()
  ) {
    const url = await props.host.files.imageUrl(source, file);
    const size = await imageSize(url);
    if (!props.editor.editable()) return;
    props.editor.add(
      { kind: 'image', source, file, alt: alt.slice(0, 200), ...size },
      center
    );
  }
  async function upload(file: File) {
    const center = props.editor.center();
    setFailed(false);
    setUploading(true);
    const id = await props.host.files.upload(file);
    setUploading(false);
    if (!id) {
      setFailed(true);
      return;
    }
    await addImage('sfs', id, file.name, center);
  }
  function pick(file: PickedFile) {
    const mode = picking();
    setPicking(undefined);
    if (mode === 'image')
      return fireAndForget(
        addImage('dss', file.id, file.name),
        'board-toolbar'
      );
    props.editor.add({
      kind: 'board',
      documentId: file.id,
      fileType: file.fileType,
      width: 240,
      height: 144,
    });
  }

  return (
    <>
      <div class="absolute right-3 bottom-3 flex items-center gap-1 rounded-full border border-edge-muted bg-surface p-1 shadow-sm">
        <Button
          size="icon-sm"
          variant="ghost"
          disabled={props.editor.full()}
          aria-label={t('markdownEditor.boardAddSection')}
          tooltip={t('markdownEditor.boardAddSection')}
          onClick={() =>
            props.editor.add({
              kind: 'section',
              title: '',
              color: 'blue',
              width: 560,
              height: 420,
            })
          }
        >
          <SectionIcon class="size-4 touch:size-5" />
        </Button>
        <Button
          size="icon-sm"
          variant={props.editor.connecting() ? 'secondary' : 'ghost'}
          aria-pressed={!!props.editor.connecting()}
          disabled={props.editor.full()}
          aria-label={t('markdownEditor.boardAddArrow')}
          tooltip={t('markdownEditor.boardAddArrow')}
          onClick={props.editor.toggleConnecting}
        >
          <FlowArrow class="size-4 touch:size-5" />
        </Button>
        <Button
          size="icon-sm"
          variant="ghost"
          disabled={uploading() || props.editor.full()}
          aria-label={t('markdownEditor.boardAddImage')}
          tooltip={t('markdownEditor.boardAddImage')}
          onClick={() => setPicking('image')}
        >
          <ImageIcon class="size-4 touch:size-5" />
        </Button>
        <Button
          size="icon-sm"
          variant="ghost"
          disabled={props.editor.full()}
          aria-label={t('markdownEditor.boardAddBoard')}
          tooltip={t('markdownEditor.boardAddBoard')}
          onClick={() => setPicking('reference')}
        >
          <NestedBoard class="size-4 touch:size-5" />
        </Button>
      </div>
      <Show
        when={
          props.editor.connecting() ||
          uploading() ||
          failed() ||
          props.editor.full()
        }
      >
        <div
          role="status"
          class="absolute inset-x-3 top-3 mx-auto flex w-fit items-center gap-2 rounded-md border border-edge-muted bg-surface py-1 pr-1 pl-3 text-sm shadow-sm"
        >
          <Switch>
            <Match when={props.editor.connecting()}>
              {(current) => (
                <>
                  {current().from
                    ? t('markdownEditor.boardConnectTo')
                    : t('markdownEditor.boardConnectFrom')}
                  <Button
                    size="icon-sm"
                    variant="ghost"
                    aria-label={t('markdownEditor.boardCancel')}
                    onClick={props.editor.toggleConnecting}
                  >
                    <Close class="size-4 touch:size-5" />
                  </Button>
                </>
              )}
            </Match>
            <Match when={uploading()}>
              <span class="py-1 pr-2">
                {t('markdownEditor.boardUploading')}
              </span>
            </Match>
            <Match when={failed()}>
              <span class="py-1 pr-2 text-failure-ink">
                {t('markdownEditor.boardUploadFailed')}
              </span>
            </Match>
            <Match when={props.editor.full()}>
              <span class="py-1 pr-2">
                {t('markdownEditor.boardFull', {
                  count: MAX_BOARD_ELEMENTS,
                })}
              </span>
            </Match>
          </Switch>
        </div>
      </Show>
      <input
        ref={input}
        type="file"
        accept="image/*"
        class="hidden"
        onChange={(event) => {
          const file = event.currentTarget.files?.[0];
          event.currentTarget.value = '';
          if (file) fireAndForget(upload(file), 'board-toolbar');
        }}
      />
      <Dialog
        open={!!picking()}
        onOpenChange={(open) => {
          if (!open) setPicking(undefined);
        }}
      >
        <Panel depth={2} class="h-[min(28rem,80dvh)] w-full">
          <Show when={picking()}>
            {(mode) => (
              <props.host.files.Picker
                mode={mode()}
                touch={isTouchDevice()}
                onSelect={pick}
                onClose={() => setPicking(undefined)}
              >
                <Show when={mode() === 'image'}>
                  <Button
                    variant="ghost"
                    class="m-2"
                    onClick={() => {
                      setPicking(undefined);
                      input?.click();
                    }}
                  >
                    {t('markdownEditor.boardUpload')}
                  </Button>
                </Show>
              </props.host.files.Picker>
            )}
          </Show>
        </Panel>
      </Dialog>
    </>
  );
}
