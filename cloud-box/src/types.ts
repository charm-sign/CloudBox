// TypeScript types matching Rust backend models

export interface FileEntry {
  id: string;
  name: string;
  path: string;
  size: number;
  modified_at: number;
  created_at: number;
  available: boolean;
}

export interface ShareLink {
  id: string;
  file_id: string;
  created_at: number;
  expires_at: number | null;
  download_limit: number | null;
  download_count: number;
  active: boolean;
}

export interface ShareOptions {
  expires_in_seconds?: number;
  download_limit?: number;
}

export interface ServerStatus {
  running: boolean;
  address: string;
  port: number;
}

// Tailscale 状态
export interface TailscaleStatus {
  installed: boolean;
  connected: boolean;
  ip_address: string | null;
  hostname: string | null;
  error: string | null;
}

// 隧道状态
export type TunnelStatus = 
  | { status: 'Disconnected' }
  | { status: 'Connecting' }
  | { status: 'Connected'; url: string }
  | { status: 'Error'; message: string };

// 分享模式
export type ShareMode = 'local' | 'tunnel' | 'tailscale';

// 分享URLs
export interface ShareUrls {
  local: string;
  tunnel?: string;
  tailscale?: string;
}

// Utility functions
export function formatFileSize(bytes: number): string {
  if (bytes === 0) return '0 B';
  const k = 1024;
  const sizes = ['B', 'KB', 'MB', 'GB', 'TB'];
  const i = Math.floor(Math.log(bytes) / Math.log(k));
  return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i];
}

export function formatDate(timestamp: number): string {
  return new Date(timestamp * 1000).toLocaleString();
}
