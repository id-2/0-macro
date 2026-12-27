import { AskMacroButton } from '@app/features/chat/ChatWithAgentButton';
import { ExtensionSidePanelSections } from '@app/lib/extension-host/views/extension-side-panel-sections';
import { HeaderActionGroup } from '@components/app/HeaderActionGroup';
import {
  FileDetailsSection,
  FilePropertiesSection,
  SidePanel,
} from '@components/app/side-panel';
import { useBlockId } from '@core/block';
import { blockMetadataSignal } from '@core/signal/load';
import { useBlockDocumentName } from '@core/util/currentBlockDocumentName';

export function PdfSidePanelSections() {
  const documentId = useBlockId();
  const name = useBlockDocumentName('Unknown Filename');
  return (
    <>
      <SidePanel.HeaderActions>
        <PdfHeaderActions />
      </SidePanel.HeaderActions>
      <FileDetailsSection order={20} />
      <FilePropertiesSection order={30} />
      <ExtensionSidePanelSections
        object={{ type: 'file', id: documentId, title: name() }}
      />
    </>
  );
}

function PdfHeaderActions() {
  const documentId = useBlockId();
  const name = useBlockDocumentName('Unknown Filename');
  const fileType = () => blockMetadataSignal()?.fileType;

  return (
    <HeaderActionGroup label="Actions">
      <AskMacroButton
        grouped
        entity={{
          type: 'document',
          id: documentId,
          name: name(),
          fileType: fileType(),
        }}
      />
    </HeaderActionGroup>
  );
}
