import { createCssVariablesTheme } from 'shiki/core';

const SYNTAX_CSS_VARIABLE_PREFIX = '--syntax-';

export const SYNTAX_THEME_NAME = 'chimera';

/**
 * Colors tokens with the syntax CSS variables of the application theme, so
 * highlighted code follows the theme color and mode without highlighting again.
 */
export const syntaxTheme = createCssVariablesTheme({
  name: SYNTAX_THEME_NAME,
  variablePrefix: SYNTAX_CSS_VARIABLE_PREFIX,
});
