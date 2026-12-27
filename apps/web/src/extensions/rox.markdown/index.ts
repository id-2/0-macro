// Web module of `rox.markdown`: the Markdown file document provider.

import {
  defineExtension,
  type ExtensionManifest,
} from '@rox-one/extension-sdk';
import { MarkdownEditor } from './markdown-editor';
import manifest from './rox-extension.json';

export default defineExtension(manifest as unknown as ExtensionManifest, {
  handlers: {
    markdownEditor: MarkdownEditor,
  },
});
