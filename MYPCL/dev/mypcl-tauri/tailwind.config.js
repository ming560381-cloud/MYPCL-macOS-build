export default {
  content: ['./index.html', './src/renderer/**/*.{vue,ts,tsx}'],
  darkMode: 'class',
  theme: {
    extend: {
      colors: {
        accent: {
          DEFAULT: 'rgb(var(--accent-rgb) / <alpha-value>)',
          soft: 'rgb(var(--accent-soft-rgb) / <alpha-value>)',
          deep: 'rgb(var(--accent-deep-rgb) / <alpha-value>)',
        },
      },
      fontFamily: {
        sans: [
          '"HarmonyOS Sans SC"',
          '"MiSans"',
          '"Microsoft YaHei UI"',
          '"PingFang SC"',
          '"Segoe UI Variable"',
          'system-ui',
          'sans-serif',
        ],
        display: [
          '"Outfit"',
          '"Segoe UI Variable Display"',
          '"HarmonyOS Sans SC"',
          '"PingFang SC"',
          'sans-serif',
        ],
        mono: ['"Cascadia Mono"', '"JetBrains Mono"', '"SF Mono"', 'Consolas', 'monospace'],
      },
      boxShadow: {
        glass: '0 10px 30px -12px rgba(24, 58, 108, 0.16), 0 1px 0 rgba(255, 255, 255, 0.7) inset',
        'glass-dark': '0 12px 34px -14px rgba(0, 0, 0, 0.55), 0 1px 0 rgba(255, 255, 255, 0.08) inset',
        btn: '0 10px 22px -8px rgb(var(--accent-rgb) / 0.55)',
      },
    },
  },
  plugins: [],
};
