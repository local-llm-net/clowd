/** @type {import('tailwindcss').Config} */
export default {
  content: [
    './index.html',
    './src/**/*.{vue,js,ts,jsx,tsx}',
  ],
  darkMode: 'class',
  theme: {
    extend: {
      colors: {
        // Match existing Iced theme colors
        'bg-primary': '#0f0f0f',
        'bg-secondary': '#171717',
        'bg-tertiary': '#262626',
        'text-primary': '#fafafa',
        'text-secondary': '#a1a1aa',
        'accent': '#3b82f6',
        'accent-hover': '#2563eb',
        'border': '#27272a',
        'success': '#22c55e',
        'warning': '#eab308',
        'error': '#ef4444',
        'info': '#6699ee',
      },
      fontFamily: {
        sans: ['Inter', 'system-ui', '-apple-system', 'sans-serif'],
        mono: ['JetBrains Mono', 'Menlo', 'Monaco', 'monospace'],
      },
      fontSize: {
        'xxs': '0.625rem',
      },
      spacing: {
        '18': '4.5rem',
        '22': '5.5rem',
      },
      animation: {
        'spin-slow': 'spin 2s linear infinite',
        'pulse-slow': 'pulse 3s cubic-bezier(0.4, 0, 0.6, 1) infinite',
      },
    },
  },
  plugins: [],
}
