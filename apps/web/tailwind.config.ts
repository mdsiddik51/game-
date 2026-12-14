import type { Config } from 'tailwindcss';

const config: Config = {
  content: [
    './app/**/*.{js,ts,jsx,tsx,mdx}',
    './components/**/*.{js,ts,jsx,tsx,mdx}',
    './features/**/*.{js,ts,jsx,tsx,mdx}',
    './game/**/*.{js,ts,jsx,tsx,mdx}',
  ],
  theme: {
    extend: {
      colors: {
        void: '#030712',
        hull: '#0a1120',
        panel: '#0f1a2e',
        cyanGlow: '#06b6d4',
        electric: '#38bdf8',
        alertRed: '#ef4444',
        amberWarn: '#f59e0b',
        emeraldOk: '#10b981',
      },
      fontFamily: {
        display: ['"Orbitron"', '"Rajdhani"', '"Segoe UI"', 'ui-sans-serif', 'system-ui'],
        sans: ['"Inter"', '"Segoe UI"', 'ui-sans-serif', 'system-ui'],
        mono: ['"JetBrains Mono"', '"Cascadia Code"', 'ui-monospace', 'monospace'],
      },
      animation: {
        'pulse-slow': 'pulse 3s cubic-bezier(0.4, 0, 0.6, 1) infinite',
        scanline: 'scanline 8s linear infinite',
      },
      keyframes: {
        scanline: {
          '0%': { transform: 'translateY(-100%)' },
          '100%': { transform: 'translateY(100%)' },
        },
      },
    },
  },
  plugins: [],
};

export default config;
