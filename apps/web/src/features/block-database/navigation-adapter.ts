import { openProject } from '@app/features/projects/open-project';
import { projectIsVisible } from '@app/features/projects/queries/project-identity';
import { refreshProjectReferences } from '@app/features/projects/queries/project-revalidation';
import { useSplitLayout } from '@components/app/split-layout/layout';
import { fileTypeToBlockName } from '@core/constant/allBlocks';
import { fireAndForget } from '@core/util/fireAndForget';
import { openInNewSplitForMention } from '@core/util/openInNewSplit';
<<<<<<< HEAD
||||||| 969dd62ca1
import { getItemPreview, isAccessiblePreviewItem } from '@queries/preview';
=======
import {
  getItemPreview,
  isAccessiblePreviewItem,
  isDatabaseRowPreviewItem,
} from '@queries/preview';
>>>>>>> 81e2d2a0eea5de97883b081ece85f1797b73975b
import { Telemetry } from '@rox-one/observability';
import { getItemPreview, isAccessiblePreviewItem } from '@queries/preview';
import { openDatabaseRow } from './database-route';

/** Capture the database's source panel before the authorized preview resolves. */
export function createDatabaseDocumentNavigation() {
  const { openWithSplit } = useSplitLayout();
  async function open(id: string) {
    await Telemetry.span('database.reference.open', async (span) => {
      span.setAttr('document.id', id);
      const preview = await getItemPreview({ type: 'document', id });
      if (!isAccessiblePreviewItem(preview)) return;
      openWithSplit(
        {
          type: fileTypeToBlockName(preview.subType?.type ?? preview.fileType),
          id,
        },
        { preferNewSplit: openInNewSplitForMention(undefined, true) }
      );
    });
  }
  return (id: string) => fireAndForget(open(id), 'database');
}

/** Open a Projects cell's project beside the database, when the viewer can. */
export function createDatabaseProjectNavigation() {
  const layout = useSplitLayout();
  async function open(id: string) {
    await Telemetry.span('database.project_reference.open', async (span) => {
      span.setAttr('project.id', id);
      const visible = await projectIsVisible(id);
      span.setAttr('project.visible', visible);
      if (!visible) return;
      openProject(layout, id, {
        newSplit: openInNewSplitForMention(undefined, true),
      });
    });
  }
  return (id: string) => fireAndForget(open(id), 'database');
}

/** Open a database row cell's row directly in its database, when the viewer can. */
export function createDatabaseRowNavigation() {
  const { openWithSplit } = useSplitLayout();
  async function open(id: string) {
    await Telemetry.span('database.row_reference.open', async (span) => {
      span.setAttr('database_row.id', id);
      const preview = await getItemPreview({ type: 'database_row', id });
      if (
        !isDatabaseRowPreviewItem(preview) ||
        !preview.databaseId ||
        !preview.tableId
      ) {
        return;
      }
      openDatabaseRow(
        openWithSplit,
        {
          databaseId: preview.databaseId,
          tableId: preview.tableId,
          rowId: preview.id,
        },
        { newSplit: openInNewSplitForMention(undefined, true) }
      );
    });
  }
  return (id: string) => fireAndForget(open(id), 'database');
}

/** After a Projects cell's write: the projects it names read their rows again. */
export function refreshReferencedProjects() {
  fireAndForget(refreshProjectReferences(), 'database');
}
