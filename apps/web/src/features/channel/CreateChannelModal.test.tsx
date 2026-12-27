import { t } from '@app/lib/i18n';
import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from '@solidjs/testing-library';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { CreateChannelModal, openNewChannelModal } from './CreateChannelModal';

const mocks = vi.hoisted(() => ({
  createChannel: vi.fn(),
  setPicture: vi.fn(),
  chosenFiles: [] as File[],
  account: undefined as { userId: string; session: number } | undefined,
  toast: { success: vi.fn(), failure: vi.fn() },
}));

function idleMutation(mutateAsync = vi.fn()) {
  return { isPending: false, mutateAsync };
}

vi.mock('@components/app/split-layout/layout', () => ({
  useSplitLayout: () => ({ replaceOrInsertSplit: vi.fn() }),
}));
vi.mock('@core/context/user', () => ({ useUserId: () => () => 'user-1' }));
vi.mock('@core/component/Toast/Toast', () => ({ toast: mocks.toast }));
vi.mock('@core/component/RecipientSelector', () => ({
  RecipientSelector: () => <div />,
}));
vi.mock('@core/util/create', () => ({ createStaticFile: vi.fn() }));
vi.mock('@core/util/upload', () => ({
  openFilePicker: (_options: unknown, onFiles: (files: File[]) => void) =>
    onFiles(mocks.chosenFiles),
}));
vi.mock('@queries/auth/account-scope', () => ({
  currentQueryAccount: () => mocks.account,
  isCurrentQueryAccount: (account: unknown) =>
    account !== undefined && account === mocks.account,
}));
vi.mock('@queries/agents/agents', () => ({
  useAgentsQuery: () => ({ isSuccess: true, data: [] }),
}));
vi.mock('@queries/channel/channel-bots', () => ({
  useAddBotToChannelMutation: () => idleMutation(),
}));
vi.mock('@queries/channel/channels', () => ({
  useCreateChannelMutation: () => idleMutation(mocks.createChannel),
  usePatchChannelMutation: () => idleMutation(),
}));
vi.mock('@queries/channel/participants', () => ({
  useAddParticipantsMutation: () => idleMutation(),
}));
vi.mock('@queries/channel/picture', () => ({
  useChannelPicture: () => ({ url: () => undefined, isLoading: () => false }),
  useSetChannelPictureMutation: () => idleMutation(mocks.setPicture),
}));
vi.mock('@queries/contacts/recipient-source', () => ({
  useContactRecipientSource: vi.fn(),
}));
vi.mock('@queries/team/teams', () => ({
  useCurrentTeamQuery: () => ({
    isSuccess: true,
    data: { team: { id: 'team-1' } },
  }),
}));

const nameField = () => new RegExp(t('channelsUi.newChannelNameLabel'));

// Each test mounts its own dialog, so only the module's open flag carries over.
async function openModal() {
  render(() => <CreateChannelModal />);
  openNewChannelModal();
  fireEvent.input(await screen.findByRole('textbox', { name: nameField() }), {
    target: { value: 'Design reviews' },
  });
  return openNewChannelModal;
}

function create() {
  fireEvent.click(
    screen.getByRole('button', { name: t('channelsUi.newChannelNext') })
  );
  fireEvent.click(screen.getByText(t('channelsUi.newChannelPrivate')));
  fireEvent.click(
    screen.getByRole('button', { name: t('channelsUi.newChannelCreate') })
  );
}

class ResizeObserverStub {
  observe() {}
  unobserve() {}
  disconnect() {}
}

const picture = new File(['picture'], 'logo.png', { type: 'image/png' });

beforeEach(() => {
  vi.stubGlobal('ResizeObserver', ResizeObserverStub);
  // The dialog's scroll lock restores the page position as it closes.
  vi.stubGlobal('scrollTo', vi.fn());
  mocks.account = { userId: 'user-1', session: 1 };
  mocks.createChannel.mockResolvedValue({ id: 'channel-1' });
  mocks.setPicture.mockResolvedValue(undefined);
  vi.spyOn(URL, 'createObjectURL').mockReturnValue('blob:channel-picture');
  vi.spyOn(URL, 'revokeObjectURL').mockReturnValue(undefined);
});

afterEach(() => {
  cleanup();
  vi.clearAllMocks();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
  mocks.chosenFiles = [];
});

describe('CreateChannelModal', () => {
  it('says why the first step cannot continue until the channel has a name', async () => {
    render(() => <CreateChannelModal />);
    openNewChannelModal();
    const field = await screen.findByRole('textbox', { name: nameField() });
    const next = screen.getByRole('button', {
      name: t('channelsUi.newChannelNext'),
    }) as HTMLButtonElement;
    const hint = t('channelsUi.newChannelNameNeeded');

    expect(next.disabled).toBe(true);
    expect(screen.getByText(hint).id).toBe(
      next.getAttribute('aria-describedby')
    );

    fireEvent.input(field, { target: { value: 'Design reviews' } });
    expect(next.disabled).toBe(false);
    expect(screen.queryByText(hint)).toBeNull();
  });

  it('uploads the chosen picture to the channel it creates', async () => {
    mocks.chosenFiles = [picture];
    await openModal();

    fireEvent.click(
      screen.getByRole('button', {
        name: t('channelsUi.newChannelPictureUpload'),
      })
    );
    expect(
      screen.getByRole('button', {
        name: t('channelsUi.newChannelPictureReplace'),
      })
    ).toBeTruthy();
    create();

    await waitFor(() =>
      expect(mocks.setPicture).toHaveBeenCalledWith({
        channelId: 'channel-1',
        file: picture,
      })
    );
    expect(mocks.createChannel).toHaveBeenCalledWith(
      expect.objectContaining({
        channel_type: 'private',
        name: 'Design reviews',
      })
    );
  });

  it('creates the channel without a picture once it is removed', async () => {
    mocks.chosenFiles = [picture];
    await openModal();

    fireEvent.click(
      screen.getByRole('button', {
        name: t('channelsUi.newChannelPictureUpload'),
      })
    );
    fireEvent.click(
      screen.getByRole('button', {
        name: t('channelsUi.newChannelPictureRemove'),
      })
    );
    expect(
      screen.getByRole('button', {
        name: t('channelsUi.newChannelPictureUpload'),
      })
    ).toBeTruthy();
    create();

    await waitFor(() => expect(mocks.createChannel).toHaveBeenCalled());
    await screen.findByText(new RegExp(t('channelsUi.newChannelInviteTitle')));
    expect(mocks.setPicture).not.toHaveBeenCalled();
  });

  it('skips the picture when another account signs in during creation', async () => {
    mocks.chosenFiles = [picture];
    mocks.createChannel.mockImplementation(async () => {
      mocks.account = { userId: 'user-2', session: 2 };
      return { id: 'channel-1' };
    });
    await openModal();

    fireEvent.click(
      screen.getByRole('button', {
        name: t('channelsUi.newChannelPictureUpload'),
      })
    );
    create();

    await waitFor(() => expect(mocks.createChannel).toHaveBeenCalled());
    await screen.findByText(new RegExp(t('channelsUi.newChannelInviteTitle')));
    expect(mocks.setPicture).not.toHaveBeenCalled();
  });

  it('turns down a file that is not an image before the channel exists', async () => {
    mocks.chosenFiles = [
      new File(['notes'], 'notes.txt', { type: 'text/plain' }),
    ];
    await openModal();

    fireEvent.click(
      screen.getByRole('button', {
        name: t('channelsUi.newChannelPictureUpload'),
      })
    );

    expect(mocks.toast.failure).toHaveBeenCalledWith(
      'Choose a PNG, JPG, WebP, or GIF image'
    );
    expect(
      screen.queryByRole('button', {
        name: t('channelsUi.newChannelPictureReplace'),
      })
    ).toBeNull();
  });

  it('keeps focus on the picture button as the picture changes', async () => {
    mocks.chosenFiles = [picture];
    await openModal();

    const choose = screen.getByRole('button', {
      name: t('channelsUi.newChannelPictureUpload'),
    });
    choose.focus();
    fireEvent.click(choose);
    expect(document.activeElement).toBe(
      screen.getByRole('button', {
        name: t('channelsUi.newChannelPictureReplace'),
      })
    );

    const remove = screen.getByRole('button', {
      name: t('channelsUi.newChannelPictureRemove'),
    });
    remove.focus();
    fireEvent.click(remove);
    expect(document.activeElement).toBe(
      screen.getByRole('button', {
        name: t('channelsUi.newChannelPictureUpload'),
      })
    );
  });

  it('forgets the picture when the dialog closes', async () => {
    mocks.chosenFiles = [picture];
    const reopen = await openModal();

    fireEvent.click(
      screen.getByRole('button', {
        name: t('channelsUi.newChannelPictureUpload'),
      })
    );
    fireEvent.click(screen.getByRole('button', { name: t('common.close') }));
    expect(URL.revokeObjectURL).toHaveBeenCalledWith('blob:channel-picture');
    reopen();

    await screen.findByRole('button', {
      name: t('channelsUi.newChannelPictureUpload'),
    });
  });

  it('says where to try again when the picture fails to save', async () => {
    mocks.chosenFiles = [picture];
    mocks.setPicture.mockRejectedValue(new Error('upload failed'));
    vi.spyOn(console, 'error').mockReturnValue(undefined);
    await openModal();

    fireEvent.click(
      screen.getByRole('button', {
        name: t('channelsUi.newChannelPictureUpload'),
      })
    );
    create();

    await waitFor(() =>
      expect(mocks.toast.failure).toHaveBeenCalledWith(
        'Could not save the new channel’s picture. Set it again from the channel menu.'
      )
    );
    expect(mocks.createChannel).toHaveBeenCalled();
  });
});
