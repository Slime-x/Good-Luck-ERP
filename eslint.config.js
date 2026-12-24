import js from '@eslint/js'
import reactHooks from 'eslint-plugin-react-hooks'
import tseslint from 'typescript-eslint'

export default tseslint.config({
  files: ['src/**/*.{ts,tsx}', 'vite.config.ts', 'viewer/**/*.{ts,tsx}'],
  ignores: ['viewer/dist/**', 'viewer/src/contract.generated.ts'],
  extends: [js.configs.recommended, tseslint.configs.recommended],
  plugins: { 'react-hooks': reactHooks },
  rules: {
    'react-hooks/rules-of-hooks': 'error',
    'react-hooks/exhaustive-deps': 'error',
  },
})
