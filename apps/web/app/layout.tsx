import type { Metadata } from 'next';
import './globals.css';

export const metadata: Metadata = {
  title: 'SIGNAL LOST — Cooperative Sci-Fi Multiplayer Survival',
  description:
    'Your crew. Your mission. Your survival. A real-time cooperative sci-fi multiplayer survival game powered by Rust and AI.',
};

export default function RootLayout({
  children,
}: Readonly<{
  children: React.ReactNode;
}>) {
  return (
    <html lang="en">
      <body className="font-sans antialiased selection:bg-cyan-500/30 selection:text-cyan-100">
        {children}
      </body>
    </html>
  );
}
