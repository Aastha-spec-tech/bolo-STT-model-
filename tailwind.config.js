/** @type {import('tailwindcss').Config} */
export default {
  content: ['./index.html', './src/**/*.{ts,tsx}'],
  theme: {
    extend: {
      keyframes: {
        wave: {
          '0%, 100%': { height: '15%', opacity: '0.45' },
          '50%':      { height: '100%', opacity: '1' },
        },
      },
      animation: {
        wave: 'wave 700ms ease-in-out infinite',
      },
    },
  },
  plugins: [],
}
