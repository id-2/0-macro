export {
  type CreateKbDatabaseOptions,
  type CreateKbGroupOptions,
  KbDatabase,
  type KbTagSummary,
} from './database';
export { KbGroup } from './group';
export {
  type CaptureKbRecordOptions,
  type CreateKbSmartGroupOptions,
  KbNamespace,
  type KbSearchPage,
  type KbWorkspaceState,
  type SearchKbOptions,
} from './namespace';
export {
  type KbClassifyGroupHit,
  type KbClassifyResult,
  type KbClassifyTagHit,
  KbRecord,
  type KbSeeAlsoHit,
  type UpdateKbRecordOptions,
  type UpdateKbRecordTagsOptions,
} from './record';
export {
  type KbRecordHit,
  KbSmartGroup,
  type KbSmartGroupExecution,
  type KbSmartGroupFilter,
  type UpdateKbSmartGroupOptions,
} from './smart-group';
export {
  type CreateKbSmartRuleOptions,
  KbSmartRule,
  type KbSmartRuleActionSpec,
  type KbSmartRuleExecution,
  type UpdateKbSmartRuleOptions,
} from './smart-rule';
