import { useState, useEffect, useCallback } from 'react';
import { FileList } from './components/FileList';
import { FileAddPanel } from './components/FileAddPanel';
import { FileDetails } from './components/FileDetails';
import { ShareDialog } from './components/ShareDialog';
import type { FileEntry, ShareLink, ServerStatus as ServerStatusType } from './types';
import * as api from './api';

function App() {
  const [files, setFiles] = useState<FileEntry[]>([]);
  const [selectedFile, setSelectedFile] = useState<FileEntry | null>(null);
  const [serverStatus, setServerStatus] = useState<ServerStatusType | null>(null);
  const [serverAddress, setServerAddress] = useState<string | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [shareDialogFile, setShareDialogFile] = useState<FileEntry | null>(null);
  const [searchQuery, setSearchQuery] = useState('');

  const loadFiles = useCallback(async () => {
    try {
      setLoading(true);
      const fileList = await api.listFiles();
      setFiles(fileList);
      setError(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : '加载失败');
    } finally {
      setLoading(false);
    }
  }, []);

  const loadServerStatus = useCallback(async () => {
    try {
      const status = await api.getServerStatus();
      setServerStatus(status);
      if (status.running) {
        const address = await api.getServerAddress();
        setServerAddress(address);
      }
    } catch (err) {
      console.error('获取服务器状态失败:', err);
    }
  }, []);

  useEffect(() => {
    loadFiles();
    loadServerStatus();
  }, [loadFiles, loadServerStatus]);

  const filteredFiles = searchQuery.trim()
    ? files.filter(f => f.name.toLowerCase().includes(searchQuery.toLowerCase()))
    : files;

  const handleAddFile = async (path: string) => {
    try {
      const newFile = await api.registerFile(path);
      setFiles(prev => [newFile, ...prev]);
      setError(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : '添加失败');
      throw err;
    }
  };

  const handleRemoveFile = async (id: string) => {
    try {
      await api.removeFile(id);
      setFiles(files.filter(f => f.id !== id));
      if (selectedFile?.id === id) setSelectedFile(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : '移除失败');
    }
  };

  const handleShareCreated = (share: ShareLink) => {
    console.log('Share created:', share);
  };

  return (
    <div className="min-h-screen" style={{ background: 'var(--bg-primary)' }}>
      {/* Header */}
      <header className="glass sticky top-0 z-40 border-b" style={{ borderColor: 'var(--border)' }}>
        <div className="max-w-6xl mx-auto px-6 h-14 flex items-center justify-between">
          <div className="flex items-center gap-3">
            <div className="w-8 h-8 rounded-lg bg-gradient-to-br from-blue-500 to-blue-600 flex items-center justify-center">
              <svg className="w-5 h-5 text-white" fill="none" stroke="currentColor" viewBox="0 0 24 24">
                <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M7 16a4 4 0 01-.88-7.903A5 5 0 1115.9 6L16 6a5 5 0 011 9.9M15 13l-3-3m0 0l-3 3m3-3v12" />
              </svg>
            </div>
            <span className="text-lg font-semibold" style={{ color: 'var(--text-primary)' }}>云匣</span>
          </div>
          
          {/* Server Status */}
          <div className="flex items-center gap-2 text-sm" style={{ color: 'var(--text-secondary)' }}>
            <span className={`w-2 h-2 rounded-full ${serverStatus?.running ? 'bg-green-500' : 'bg-gray-400'}`}></span>
            <span>{serverStatus?.running ? `端口 ${serverStatus.port}` : '离线'}</span>
          </div>
        </div>
      </header>

      {/* Main Content */}
      <main className="max-w-6xl mx-auto px-6 py-8">
        {/* Error Toast */}
        {error && (
          <div className="mb-6 p-4 rounded-xl bg-red-50 dark:bg-red-900/20 text-red-600 dark:text-red-400 text-sm flex items-center justify-between">
            <span>{error}</span>
            <button onClick={() => setError(null)} className="ml-4 hover:opacity-70">✕</button>
          </div>
        )}

        <div className="grid grid-cols-1 lg:grid-cols-5 gap-6">
          {/* Left Panel - File List */}
          <div className="lg:col-span-3 space-y-4">
            {/* Add File Card */}
            <div className="rounded-2xl p-6" style={{ background: 'var(--bg-secondary)', boxShadow: 'var(--shadow-sm)' }}>
              <FileAddPanel onAddFile={handleAddFile} disabled={loading} />
            </div>

            {/* File List Card */}
            <div className="rounded-2xl overflow-hidden" style={{ background: 'var(--bg-secondary)', boxShadow: 'var(--shadow-sm)' }}>
              {/* Search */}
              <div className="p-4 border-b" style={{ borderColor: 'var(--border)' }}>
                <div className="relative">
                  <svg className="absolute left-3 top-1/2 -translate-y-1/2 w-4 h-4" style={{ color: 'var(--text-secondary)' }} fill="none" stroke="currentColor" viewBox="0 0 24 24">
                    <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M21 21l-6-6m2-5a7 7 0 11-14 0 7 7 0 0114 0z" />
                  </svg>
                  <input
                    type="text"
                    placeholder="搜索文件..."
                    value={searchQuery}
                    onChange={(e) => setSearchQuery(e.target.value)}
                    className="w-full pl-10 pr-4 py-2.5 rounded-xl text-sm outline-none"
                    style={{ background: 'var(--bg-tertiary)', color: 'var(--text-primary)' }}
                  />
                </div>
              </div>

              {/* File Count */}
              <div className="px-4 py-3 text-xs font-medium" style={{ color: 'var(--text-secondary)' }}>
                {filteredFiles.length} 个文件
              </div>

              {/* Files */}
              {loading ? (
                <div className="p-12 text-center" style={{ color: 'var(--text-secondary)' }}>
                  <div className="w-6 h-6 border-2 border-blue-500 border-t-transparent rounded-full animate-spin mx-auto"></div>
                </div>
              ) : (
                <FileList
                  files={filteredFiles}
                  selectedFileId={selectedFile?.id ?? null}
                  onSelectFile={(f) => setSelectedFile(f.id === selectedFile?.id ? null : f)}
                  onRemoveFile={handleRemoveFile}
                  onShareFile={setShareDialogFile}
                />
              )}
            </div>
          </div>

          {/* Right Panel - Details */}
          <div className="lg:col-span-2">
            <div className="rounded-2xl sticky top-20" style={{ background: 'var(--bg-secondary)', boxShadow: 'var(--shadow-sm)' }}>
              <FileDetails
                file={selectedFile}
                serverAddress={serverAddress}
                onShare={setShareDialogFile}
                onRevokeShare={(id) => console.log('Revoke:', id)}
              />
            </div>
          </div>
        </div>
      </main>

      {/* Share Dialog */}
      {shareDialogFile && (
        <ShareDialog
          file={shareDialogFile}
          serverAddress={serverAddress}
          onClose={() => setShareDialogFile(null)}
          onShareCreated={handleShareCreated}
        />
      )}
    </div>
  );
}

export default App;
