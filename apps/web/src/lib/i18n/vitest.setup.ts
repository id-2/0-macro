/**
 * Runs tests in English. The interface starts in Russian until someone picks a
 * language, but tests name controls by their English source text. A test about
 * another language, or about the default, sets or clears it itself.
 */
if (typeof localStorage !== 'undefined') {
  localStorage.setItem('interface-language-v1', 'en');
}
