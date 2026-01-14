import { useState, useEffect } from 'react';
import { writeText } from '@tauri-apps/plugin-clipboard-manager';
import { FileEntry, ShareLink, TailscaleStatus, TunnelStatus, ShareMode, formatFileSize } from '../types';
import * as api from '../api';

interface ShareDialogProps {
  file: FileEntry;
  serverAddress: string | null;
  onClose: () => void;
  onShareCreated: (share: ShareLink) => void;
}

export function ShareDialog({ file, serverAddress, onClose, onShareCreated }: ShareDialogProps) {
  const [activeTab, setActiveTab] = useState<ShareMode>('local');
  const [expiration, setExpiration] = useState<string>('never');
  const [limit, setLimit] = useState<string>('unlimited');
  const [isCreating, setIsCreating] = useState(false);
  const [createdShare, setCreatedShare] = useState<ShareLink | null>(null);
  const [copied, setCopied] = useState(false);
  const [error, setError] = useState<string | null>(null);
  
  const [tailscale, setTailscale] = useState<TailscaleStatus | null>(null);
  const [tunnel, setTunnel] = useState<TunnelStatus>({ status: 'Disconnected' });
  const [cloudflaredOk, setCloudflaredOk] = useState<boolean | null>(null);
  const [tunnelLoading, setTunnelLoading] = useState(false);

  useEffect(() => {
    api.getTailscaleStatus().then(setTailscale).catch(console.error);
    api.isCloudflaredInstalled().then(setCloudflaredOk).catch(console.error);
    api.getTunnelStatus().then(setTunnel).catch(console.error);
  }, []);

  const getExpSeconds = () => {
    const map: Record<string, number | undefined> = {
      '1h': 3600, '24h': 86400, '7d': 604800, '30d': 2592000, 'never': undefined
    };
    return map[expiration];
  };

  const getLimit = () => {
    const map: Record<string, number | undefined> = {
      '1': 1, '5': 5, '10': 10, 'unlimited': undefined
    };
    return map[limit];
  };

  const getUrl = (shareId: string, mode: ShareMode = activeTab): string => {
    const port = 8765;
    if (mode === 'local') return serverAddress ? `${serverAddress}/d/${shareId}` : `http://localhost:${port}/d/${shareId}`;
    if (mode === 'tailscale' && tailscale?.ip_address) return `http://${tailscale.ip_address}:${port}/d/${shareId}`;
    if (mode === 'tunnel' && tunnel.status === 'Connected') return `${tunnel.url}/d/${shareId}`;
    return '';
  };

  const handleCreate = async () => {
    setIsCreating(true);
    setError(null);
    try {
      const share = await api.createShare(file.id, getExpSeconds(), getLimit());
      setCreatedShare(share);
      onShareCreated(share);
    } catch (err) {
      setError(err instanceof Error ? err.message : '创建失败');
    } finally {
      setIsCreating(false);
    }
  };

  const handleCopy = async (url?: string) => {
    const u = url || (createdShare ? getUrl(createdShare.id) : '');
    if (!u) return;
    try {
      await writeText(u);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch (err) {
      console.error('复制失败:', err);
    }
  };

  const handleStartTunnel = async () => {
    setTunnelLoading(true);
    try {
      await api.startTunnel();
      const poll = async () => {
        const s = await api.getTunnelStatus();
        setTunnel(s);
        if (s.status === 'Connecting') setTimeout(poll, 1000);
      };
      poll();
    } catch (err) {
      setError(err instanceof Error ? err.message : '启动失败');
    } finally {
      setTunnelLoading(false);
    }
  };

  const tabs = [
    { id: 'local' as ShareMode, label: '局域网', icon: '🏠' },
    { id: 'tunnel' as ShareMode, label: '公网', icon: '🌐' },
    { id: 'tailscale' as ShareMode, label: 'Tailscale', icon: '🔗' },
  ];

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center p-4 bg-black/40 backdrop-blur-sm">
      <div className="w-full max-w-md rounded-2xl overflow-hidden" style={{ background: 'var(--bg-secondary)', boxShadow: 'var(--shadow)' }}>
        {/* Header */}
        <div className="px-5 py-4 flex items-center justify-between border-b" style={{ borderColor: 'var(--border)' }}>
          <h2 className="text-base font-semibold" style={{ color: 'var(--text-primary)' }}>
            {createdShare ? '分享链接' : '创建分享'}
          </h2>
          <button onClick={onClose} className="w-8 h-8 rounded-full flex items-center justify-center hover:bg-gray-100 dark:hover:bg-white/10">
            <svg className="w-4 h-4" style={{ color: 'var(--text-secondary)' }} fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M6 18L18 6M6 6l12 12" />
            </svg>
          </button>
        </div>

        {/* File Info */}
        <div className="px-5 py-4 flex items-center gap-3 border-b" style={{ borderColor: 'var(--border)', background: 'var(--bg-tertiary)' }}>
          <span className="text-2xl">📄</span>
          <div className="flex-1 min-w-0">
            <p className="font-medium text-sm truncate" style={{ color: 'var(--text-primary)' }}>{file.name}</p>
            <p className="text-xs" style={{ color: 'var(--text-secondary)' }}>{formatFileSize(file.size)}</p>
          </div>
        </div>

        {/* Tabs */}
        <div className="flex border-b" style={{ borderColor: 'var(--border)' }}>
          {tabs.map(tab => (
            <button key={tab.id} onClick={() => setActiveTab(tab.id)}
              className={`flex-1 py-3 text-sm font-medium transition-colors ${
                activeTab === tab.id ? 'text-blue-500 border-b-2 border-blue-500' : ''
              }`}
              style={activeTab !== tab.id ? { color: 'var(--text-secondary)' } : {}}>
              {tab.icon} {tab.label}
            </button>
          ))}
        </div>

        {/* Content */}
        <div className="p-5">
          {error && (
            <div className="mb-4 p-3 rounded-xl bg-red-50 dark:bg-red-900/20 text-red-600 text-sm">{error}</div>
          )}

          {/* Local Tab */}
          {activeTab === 'local' && (
            <div className="space-y-4">
              <p className="text-sm" style={{ color: 'var(--text-secondary)' }}>同一网络内的设备可访问</p>
              {createdShare && (
                <UrlBox url={getUrl(createdShare.id, 'local')} copied={copied} onCopy={() => handleCopy(getUrl(createdShare.id, 'local'))} />
              )}
            </div>
          )}

          {/* Tunnel Tab */}
          {activeTab === 'tunnel' && (
            <div className="space-y-4">
              {cloudflaredOk === false ? (
                <div className="text-center py-6">
                  <p className="text-sm mb-3" style={{ color: 'var(--text-secondary)' }}>需要安装 cloudflared</p>
                  <a href="https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/downloads/"
                    target="_blank" rel="noopener noreferrer"
                    className="inline-block px-4 py-2 rounded-xl text-sm font-medium text-white bg-orange-500 hover:bg-orange-600">
                    下载安装
                  </a>
                </div>
              ) : tunnel.status === 'Disconnected' ? (
                <div className="text-center py-6">
                  <p className="text-sm mb-3" style={{ color: 'var(--text-secondary)' }}>启用后任何人可通过互联网下载</p>
                  <button onClick={handleStartTunnel} disabled={tunnelLoading}
                    className="px-5 py-2.5 rounded-xl text-sm font-medium text-white bg-blue-500 hover:bg-blue-600 disabled:opacity-50">
                    {tunnelLoading ? '启动中...' : '启用公网分享'}
                  </button>
                </div>
              ) : tunnel.status === 'Connecting' ? (
                <div className="text-center py-6">
                  <div className="w-8 h-8 border-2 border-blue-500 border-t-transparent rounded-full animate-spin mx-auto mb-3"></div>
                  <p className="text-sm" style={{ color: 'var(--text-secondary)' }}>正在建立连接...</p>
                </div>
              ) : tunnel.status === 'Connected' ? (
                <div className="space-y-3">
                  <div className="flex items-center gap-2 text-green-500 text-sm">
                    <span className="w-2 h-2 bg-green-500 rounded-full"></span>
                    公网分享已启用
                  </div>
                  {createdShare && <UrlBox url={getUrl(createdShare.id, 'tunnel')} copied={copied} onCopy={() => handleCopy(getUrl(createdShare.id, 'tunnel'))} />}
                  <button onClick={() => api.stopTunnel().then(() => setTunnel({ status: 'Disconnected' }))}
                    className="text-xs text-red-500 hover:text-red-600">停止公网分享</button>
                </div>
              ) : (
                <div className="text-center py-6 text-red-500 text-sm">
                  <p>连接失败</p>
                  <button onClick={handleStartTunnel} className="mt-2 text-blue-500">重试</button>
                </div>
              )}
            </div>
          )}

          {/* Tailscale Tab */}
          {activeTab === 'tailscale' && (
            <div className="space-y-4">
              {!tailscale ? (
                <div className="text-center py-6">
                  <div className="w-6 h-6 border-2 border-blue-500 border-t-transparent rounded-full animate-spin mx-auto"></div>
                </div>
              ) : !tailscale.installed ? (
                <div className="text-center py-6">
                  <p className="text-sm mb-3" style={{ color: 'var(--text-secondary)' }}>需要安装 Tailscale</p>
                  <a href="https://tailscale.com/download" target="_blank" rel="noopener noreferrer"
                    className="inline-block px-4 py-2 rounded-xl text-sm font-medium text-white bg-blue-500 hover:bg-blue-600">
                    下载安装
                  </a>
                </div>
              ) : !tailscale.connected ? (
                <div className="text-center py-6">
                  <p className="text-sm" style={{ color: 'var(--text-secondary)' }}>Tailscale 未连接</p>
                  <p className="text-xs mt-1" style={{ color: 'var(--text-secondary)' }}>{tailscale.error || '请先登录'}</p>
                </div>
              ) : (
                <div className="space-y-3">
                  <div className="flex items-center gap-2 text-green-500 text-sm">
                    <span className="w-2 h-2 bg-green-500 rounded-full"></span>
                    已连接 {tailscale.hostname && <span className="text-xs" style={{ color: 'var(--text-secondary)' }}>({tailscale.hostname})</span>}
                  </div>
                  <p className="text-xs" style={{ color: 'var(--text-secondary)' }}>Tailscale 网络内的设备可访问</p>
                  {createdShare && tailscale.ip_address && (
                    <UrlBox url={getUrl(createdShare.id, 'tailscale')} copied={copied} onCopy={() => handleCopy(getUrl(createdShare.id, 'tailscale'))} />
                  )}
                </div>
              )}
            </div>
          )}

          {/* Options (only before creating) */}
          {!createdShare && (
            <div className="mt-6 pt-5 border-t space-y-4" style={{ borderColor: 'var(--border)' }}>
              {/* Expiration */}
              <div>
                <label className="text-xs font-medium mb-2 block" style={{ color: 'var(--text-secondary)' }}>过期时间</label>
                <div className="flex flex-wrap gap-2">
                  {['never', '1h', '24h', '7d', '30d'].map(v => (
                    <button key={v} onClick={() => setExpiration(v)}
                      className={`px-3 py-1.5 rounded-lg text-xs font-medium transition-colors ${
                        expiration === v ? 'bg-blue-500 text-white' : ''
                      }`}
                      style={expiration !== v ? { background: 'var(--bg-tertiary)', color: 'var(--text-primary)' } : {}}>
                      {{ never: '永不', '1h': '1小时', '24h': '24小时', '7d': '7天', '30d': '30天' }[v]}
                    </button>
                  ))}
                </div>
              </div>

              {/* Limit */}
              <div>
                <label className="text-xs font-medium mb-2 block" style={{ color: 'var(--text-secondary)' }}>下载限制</label>
                <div className="flex flex-wrap gap-2">
                  {['unlimited', '1', '5', '10'].map(v => (
                    <button key={v} onClick={() => setLimit(v)}
                      className={`px-3 py-1.5 rounded-lg text-xs font-medium transition-colors ${
                        limit === v ? 'bg-blue-500 text-white' : ''
                      }`}
                      style={limit !== v ? { background: 'var(--bg-tertiary)', color: 'var(--text-primary)' } : {}}>
                      {{ unlimited: '无限制', '1': '1次', '5': '5次', '10': '10次' }[v]}
                    </button>
                  ))}
                </div>
              </div>
            </div>
          )}

          {/* Share Info */}
          {createdShare && (
            <div className="mt-4 text-xs space-y-1" style={{ color: 'var(--text-secondary)' }}>
              {createdShare.expires_at && <p>过期: {new Date(createdShare.expires_at * 1000).toLocaleString()}</p>}
              {createdShare.download_limit && <p>限制: {createdShare.download_limit} 次</p>}
              {!createdShare.expires_at && !createdShare.download_limit && <p>永久有效，无限制</p>}
            </div>
          )}
        </div>

        {/* Footer */}
        <div className="px-5 py-4 flex justify-end gap-3 border-t" style={{ borderColor: 'var(--border)' }}>
          {createdShare ? (
            <button onClick={onClose} className="px-5 py-2.5 rounded-xl text-sm font-medium text-white bg-blue-500 hover:bg-blue-600">
              完成
            </button>
          ) : (
            <>
              <button onClick={onClose} className="px-5 py-2.5 rounded-xl text-sm font-medium" 
                style={{ color: 'var(--text-primary)', background: 'var(--bg-tertiary)' }}>
                取消
              </button>
              <button onClick={handleCreate} disabled={isCreating}
                className="px-5 py-2.5 rounded-xl text-sm font-medium text-white bg-blue-500 hover:bg-blue-600 disabled:opacity-50 flex items-center gap-2">
                {isCreating && <div className="w-4 h-4 border-2 border-white border-t-transparent rounded-full animate-spin"></div>}
                创建链接
              </button>
            </>
          )}
        </div>
      </div>
    </div>
  );
}

function UrlBox({ url, copied, onCopy }: { url: string; copied: boolean; onCopy: () => void }) {
  if (!url) return null;
  return (
    <div className="flex gap-2">
      <input type="text" readOnly value={url}
        className="flex-1 px-3 py-2 rounded-xl text-xs font-mono outline-none"
        style={{ background: 'var(--bg-tertiary)', color: 'var(--text-primary)' }} />
      <button onClick={onCopy}
        className={`px-4 py-2 rounded-xl text-xs font-medium transition-colors ${
          copied ? 'bg-green-500 text-white' : 'bg-blue-500 text-white hover:bg-blue-600'
        }`}>
        {copied ? '已复制' : '复制'}
      </button>
    </div>
  );
}

export default ShareDialog;
