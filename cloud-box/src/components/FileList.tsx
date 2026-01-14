import { FileEntry, formatFileSize } from '../types';

interface FileListProps {
  files: FileEntry[];
  selectedFileId: string | null;
  onSelectFile: (file: FileEntry) => void;
  onRemoveFile: (id: string) => void;
  onShareFile: (file: FileEntry) => void;
}

export function FileList({ files, selectedFileId, onSelectFile, onRemoveFile, onShareFile }: FileListProps) {
  if (files.length === 0) {
    return (
      <div className="p-12 text-center" style={{ color: 'var(--text-secondary)' }}>
        <svg className="w-12 h-12 mx-auto mb-3 opacity-40" fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={1.5} d="M7 21h10a2 2 0 002-2V9.414a1 1 0 00-.293-.707l-5.414-5.414A1 1 0 0012.586 3H7a2 2 0 00-2 2v14a2 2 0 002 2z" />
        </svg>
        <p className="text-sm">暂无文件</p>
        <p className="text-xs mt-1 opacity-60">拖拽文件到上方区域添加</p>
      </div>
    );
  }

  return (
    <div className="divide-y" style={{ borderColor: 'var(--border)' }}>
      {files.map((file) => (
        <FileItem
          key={file.id}
          file={file}
          isSelected={file.id === selectedFileId}
          onSelect={() => onSelectFile(file)}
          onRemove={() => onRemoveFile(file.id)}
          onShare={() => onShareFile(file)}
        />
      ))}
    </div>
  );
}

interface FileItemProps {
  file: FileEntry;
  isSelected: boolean;
  onSelect: () => void;
  onRemove: () => void;
  onShare: () => void;
}

function FileItem({ file, isSelected, onSelect, onRemove, onShare }: FileItemProps) {
  const getFileIcon = (name: string) => {
    const ext = name.split('.').pop()?.toLowerCase();
    const iconMap: Record<string, string> = {
      pdf: '📄', doc: '📝', docx: '📝', txt: '📃',
      jpg: '🖼️', jpeg: '🖼️', png: '🖼️', gif: '🖼️', svg: '🖼️',
      mp4: '🎬', mov: '🎬', avi: '🎬', mkv: '🎬',
      mp3: '🎵', wav: '🎵', flac: '🎵',
      zip: '📦', rar: '📦', '7z': '📦', tar: '📦',
      exe: '⚙️', dmg: '⚙️', app: '⚙️',
    };
    return iconMap[ext || ''] || '📄';
  };

  return (
    <div
      onClick={onSelect}
      className={`group px-4 py-3 cursor-pointer transition-colors ${
        isSelected ? 'bg-blue-50 dark:bg-blue-900/20' : 'hover:bg-gray-50 dark:hover:bg-white/5'
      }`}
    >
      <div className="flex items-center gap-3">
        {/* Icon */}
        <span className="text-2xl">{getFileIcon(file.name)}</span>
        
        {/* Info */}
        <div className="flex-1 min-w-0">
          <div className="flex items-center gap-2">
            <span className="font-medium truncate text-sm" style={{ color: 'var(--text-primary)' }}>
              {file.name}
            </span>
            {!file.available && (
              <span className="px-1.5 py-0.5 text-[10px] rounded bg-red-100 text-red-600 dark:bg-red-900/30 dark:text-red-400">
                不可用
              </span>
            )}
          </div>
          <div className="text-xs mt-0.5" style={{ color: 'var(--text-secondary)' }}>
            {formatFileSize(file.size)}
          </div>
        </div>

        {/* Actions */}
        <div className="flex items-center gap-1 opacity-0 group-hover:opacity-100 transition-opacity">
          <button
            onClick={(e) => { e.stopPropagation(); onShare(); }}
            className="p-2 rounded-lg hover:bg-blue-100 dark:hover:bg-blue-900/30 text-blue-500"
            title="分享"
          >
            <svg className="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M8.684 13.342C8.886 12.938 9 12.482 9 12c0-.482-.114-.938-.316-1.342m0 2.684a3 3 0 110-2.684m0 2.684l6.632 3.316m-6.632-6l6.632-3.316m0 0a3 3 0 105.367-2.684 3 3 0 00-5.367 2.684zm0 9.316a3 3 0 105.368 2.684 3 3 0 00-5.368-2.684z" />
            </svg>
          </button>
          <button
            onClick={(e) => { e.stopPropagation(); onRemove(); }}
            className="p-2 rounded-lg hover:bg-red-100 dark:hover:bg-red-900/30 text-red-500"
            title="移除"
          >
            <svg className="w-4 h-4" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v6m4-6v6m1-10V4a1 1 0 00-1-1h-4a1 1 0 00-1 1v3M4 7h16" />
            </svg>
          </button>
        </div>
      </div>
    </div>
  );
}

export default FileList;
