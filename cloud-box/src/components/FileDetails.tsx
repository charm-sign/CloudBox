import { useState, useEffect } from 'react';
import { FileEntry, ShareLink, formatFileSize, formatDate } from '../types';
import * as api from '../api';

interface FileDetailsProps {
  file: FileEntry | null;
  serverAddress: string | null;
  onShare: (file: FileEntry) => void;
  onRevokeShare: (shareId: string) => void;
}

export function FileDetails({ file, serverAddress, onShare, onRevokeShare }: FileDetailsProps) {
  const [shares, setShares] = useState<ShareLink[]>([]);
  const [loading, setLoading] = useState(false);

  useEffect(() => {
    if (file) {
      setLoading(true);
      api.getFileShares(file.id)
        .then(setShares)
        .catch(console.error)
        .finally(() => setLoading(false));
    } else {
      setShares([]);
    }
  }, [file]);

  if (!file) {
    return (
      <div className="p-8 text-center" style={{ color: 'var(--text-secondary)' }}>
        <svg className="w-16 h-16 mx-auto mb-4 opacity-30" fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={1} d="M9 12h6m-6 4h6m2 5H7a2 2 0 01-2-2V5a2 2 0 012-2h5.586a1 1 0 01.707.293l5.414 5.414a1 1 0 01.293.707V19a2 2 0 01-2 2z" />
        </svg>
        <p className="text-sm">选择文件查看详情</p>
      </div>
    );
  }

  const activeShares = shares.filter(s => s.active);

  return (
    <div className="p-5">
      {/* File Header */}
      <div className="text-center pb-5 border-b" style={{ borderColor: 'var(--border)' }}>
        <div className="w-16 h-16 mx-auto mb-3 rounded-2xl flex items-center justify-center text-3xl"
          style={{ background: 'var(--bg-tertiary)' }}>
          📄
        </div>
        <h3 className="font-semibold text-base break-all" style={{ color: 'var(--text-primary)' }}>
          {file.name}
        </h3>
        <p className="text-sm mt-1" style={{ color: 'var(--text-secondary)' }}>
          {formatFileSize(file.size)}
        </p>
      </div>

      {/* File Info */}
      <div className="py-4 space-y-3 border-b" style={{ borderColor: 'var(--border)' }}>
        <InfoRow label="路径" value={file.path} truncate />
        <InfoRow label="修改时间" value={formatDate(file.modified_at)} />
        <InfoRow label="添加时间" value={formatDate(file.created_at)} />
        <InfoRow 
          label="状态" 
          value={file.available ? '可用' : '不可用'} 
          valueClass={file.available ? 'text-green-500' : 'text-red-500'}
        />
      </div>

      {/* Share Button */}
      <div className="py-4 border-b" style={{ borderColor: 'var(--border)' }}>
        <button
          onClick={() => onShare(file)}
          disabled={!file.available}
          className="w-full py-2.5 rounded-xl text-sm font-medium text-white bg-blue-500 hover:bg-blue-600 disabled:opacity-50 disabled:cursor-not-allowed transition-colors"
        >
          创建分享链接
        </button>
      </div>

      {/* Active Shares */}
      <div className="pt-4">
        <h4 className="text-xs font-medium mb-3" style={{ color: 'var(--text-secondary)' }}>
          分享链接 ({activeShares.length})
        </h4>
        
        {loading ? (
          <div className="text-center py-4">
            <div className="w-5 h-5 border-2 border-blue-500 border-t-transparent rounded-full animate-spin mx-auto"></div>
          </div>
        ) : activeShares.length === 0 ? (
          <p className="text-xs text-center py-4" style={{ color: 'var(--text-secondary)' }}>
            暂无分享链接
          </p>
        ) : (
          <div className="space-y-2">
            {activeShares.map(share => (
              <ShareItem 
                key={share.id} 
                share={share} 
                serverAddress={serverAddress}
                onRevoke={() => {
                  onRevokeShare(share.id);
                  setShares(shares.filter(s => s.id !== share.id));
                }}
              />
            ))}
          </div>
        )}
      </div>
    </div>
  );
}

function InfoRow({ label, value, truncate, valueClass }: { 
  label: string; 
  value: string; 
  truncate?: boolean;
  valueClass?: string;
}) {
  return (
    <div className="flex items-start gap-3 text-sm">
      <span className="w-16 flex-shrink-0" style={{ color: 'var(--text-secondary)' }}>{label}</span>
      <span className={`flex-1 ${truncate ? 'truncate' : ''} ${valueClass || ''}`} 
        style={valueClass ? {} : { color: 'var(--text-primary)' }}
        title={truncate ? value : undefined}>
        {value}
      </span>
    </div>
  );
}

function ShareItem({ share, serverAddress, onRevoke }: { 
  share: ShareLink; 
  serverAddress: string | null;
  onRevoke: () => void;
}) {
  const url = serverAddress ? `${serverAddress}/d/${share.id}` : `http://localhost:8765/d/${share.id}`;
  
  const handleCopy = async () => {
    try {
      const { writeText } = await import('@tauri-apps/plugin-clipboard-manager');
      await writeText(url);
    } catch (err) {
      console.error('复制失败:', err);
    }
  };

  return (
    <div className="p-3 rounded-xl text-xs" style={{ background: 'var(--bg-tertiary)' }}>
      <div className="flex items-center gap-2 mb-2">
        <span className="font-mono truncate flex-1" style={{ color: 'var(--text-primary)' }}>
          {share.id}
        </span>
        <button onClick={handleCopy} className="text-blue-500 hover:text-blue-600">复制</button>
        <button onClick={onRevoke} className="text-red-500 hover:text-red-600">撤销</button>
      </div>
      <div className="flex items-center gap-3" style={{ color: 'var(--text-secondary)' }}>
        <span>下载 {share.download_count} 次</span>
        {share.download_limit && <span>限制 {share.download_limit} 次</span>}
        {share.expires_at && <span>过期 {formatDate(share.expires_at)}</span>}
      </div>
    </div>
  );
}

export default FileDetails;
