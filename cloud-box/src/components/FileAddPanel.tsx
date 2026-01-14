import { useState, useCallback } from 'react';
import { open } from '@tauri-apps/plugin-dialog';

interface FileAddPanelProps {
  onAddFile: (path: string) => Promise<void>;
  disabled?: boolean;
}

export function FileAddPanel({ onAddFile, disabled }: FileAddPanelProps) {
  const [isDragging, setIsDragging] = useState(false);
  const [isAdding, setIsAdding] = useState(false);

  const handleSelectFile = async () => {
    try {
      const selected = await open({
        multiple: true,
        directory: false,
      });
      
      if (selected) {
        const paths = Array.isArray(selected) ? selected : [selected];
        setIsAdding(true);
        for (const path of paths) {
          await onAddFile(path);
        }
      }
    } catch (err) {
      console.error('选择文件失败:', err);
    } finally {
      setIsAdding(false);
    }
  };

  const handleDrop = useCallback(async (e: React.DragEvent) => {
    e.preventDefault();
    setIsDragging(false);
    
    const files = Array.from(e.dataTransfer.files);
    setIsAdding(true);
    
    for (const file of files) {
      // Tauri 会在 dataTransfer 中提供文件路径
      const path = (file as any).path || file.name;
      if (path && path.includes('/') || path.includes('\\')) {
        try {
          await onAddFile(path);
        } catch (err) {
          console.error('添加文件失败:', err);
        }
      }
    }
    setIsAdding(false);
  }, [onAddFile]);

  return (
    <div
      onDragOver={(e) => { e.preventDefault(); setIsDragging(true); }}
      onDragLeave={() => setIsDragging(false)}
      onDrop={handleDrop}
      onClick={handleSelectFile}
      className={`
        relative cursor-pointer rounded-xl border-2 border-dashed p-8
        transition-all duration-200 text-center
        ${isDragging 
          ? 'border-blue-400 bg-blue-50 dark:bg-blue-900/20' 
          : 'border-gray-200 dark:border-gray-700 hover:border-blue-300 hover:bg-gray-50 dark:hover:bg-white/5'
        }
        ${disabled || isAdding ? 'opacity-50 pointer-events-none' : ''}
      `}
    >
      {isAdding ? (
        <div className="flex flex-col items-center">
          <div className="w-8 h-8 border-2 border-blue-500 border-t-transparent rounded-full animate-spin"></div>
          <p className="mt-3 text-sm" style={{ color: 'var(--text-secondary)' }}>添加中...</p>
        </div>
      ) : (
        <>
          <div className="w-12 h-12 mx-auto mb-3 rounded-full flex items-center justify-center"
            style={{ background: 'var(--bg-tertiary)' }}>
            <svg className="w-6 h-6 text-blue-500" fill="none" stroke="currentColor" viewBox="0 0 24 24">
              <path strokeLinecap="round" strokeLinejoin="round" strokeWidth={2} d="M12 4v16m8-8H4" />
            </svg>
          </div>
          <p className="text-sm font-medium" style={{ color: 'var(--text-primary)' }}>
            {isDragging ? '释放以添加文件' : '点击或拖拽文件到此处'}
          </p>
          <p className="text-xs mt-1" style={{ color: 'var(--text-secondary)' }}>
            支持任意类型文件
          </p>
        </>
      )}
    </div>
  );
}

export default FileAddPanel;
