import type { NextConfig } from 'next';

const nextConfig: NextConfig = {
  transpilePackages: ['@signal-lost/shared'],
  images: {
    unoptimized: true,
  },
};

export default nextConfig;
