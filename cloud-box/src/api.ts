// Tauri API wrapper for Cloud Box commands
import { invoke } from '@tauri-apps/api/core';
import type { FileEntry, ShareLink, ServerStatus } from './types';

// File management commands
export async function registerFile(path: string): Promise<FileEntry> {
  return invoke<FileEntry>('register_file', { path });
}

export async function removeFile(id: string): Promise<void> {
  return invoke('remove_file', { id });
}

export async function listFiles(): Promise<FileEntry[]> {
  return invoke<FileEntry[]>('list_files');
}

export async function searchFiles(query: string): Promise<FileEntry[]> {
  return invoke<FileEntry[]>('search_files', { query });
}

export async function refreshAvailability(): Promise<[string, boolean][]> {
  return invoke<[string, boolean][]>('refresh_availability');
}

// Share management commands
export async function createShare(
  fileId: string,
  expiresInSeconds?: number,
  downloadLimit?: number
): Promise<ShareLink> {
  return invoke<ShareLink>('create_share', {
    fileId,
    expiresInSeconds: expiresInSeconds ?? null,
    downloadLimit: downloadLimit ?? null,
  });
}

export async function revokeShare(shareId: string): Promise<void> {
  return invoke('revoke_share', { shareId });
}

export async function getFileShares(fileId: string): Promise<ShareLink[]> {
  return invoke<ShareLink[]>('get_file_shares', { fileId });
}

// Server status commands
export async function getServerAddress(): Promise<string> {
  return invoke<string>('get_server_address');
}

export async function getServerStatus(): Promise<ServerStatus> {
  return invoke<ServerStatus>('get_server_status');
}

// Tailscale commands
import type { TailscaleStatus, TunnelStatus } from './types';

export async function getTailscaleStatus(): Promise<TailscaleStatus> {
  return invoke<TailscaleStatus>('get_tailscale_status');
}

export async function getTailscaleIp(): Promise<string | null> {
  return invoke<string | null>('get_tailscale_ip');
}

// Tunnel commands (Cloudflare Tunnel)
export async function isCloudflaredInstalled(): Promise<boolean> {
  return invoke<boolean>('is_cloudflared_installed');
}

export async function getCloudflaredDownloadUrl(): Promise<string> {
  return invoke<string>('get_cloudflared_download_url');
}

export async function startTunnel(): Promise<void> {
  return invoke('start_tunnel');
}

export async function stopTunnel(): Promise<void> {
  return invoke('stop_tunnel');
}

export async function getTunnelStatus(): Promise<TunnelStatus> {
  return invoke<TunnelStatus>('get_tunnel_status');
}

export async function getTunnelUrl(): Promise<string | null> {
  return invoke<string | null>('get_tunnel_url');
}
