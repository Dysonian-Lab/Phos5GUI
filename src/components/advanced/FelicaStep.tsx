import { useAdvanced } from '../../hooks/useAdvanced';
import { useState } from 'react';
import { DumpFilePicker } from './DumpFilePicker';

export function FelicaStep({ advanced }: { advanced: ReturnType<typeof useAdvanced> }) {
  const [info, setInfo] = useState<null | { idm: string; pmm: string }>(null);
  const [output, setOutput] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [selectedDump, setSelectedDump] = useState<string>('');

  const getErrorMessage = (e: any): string => {
    if (typeof e === 'string') return e;
    if (e && typeof e === 'object') {
      const val = Object.values(e)[0];
      return typeof val === 'string' ? val : JSON.stringify(e);
    }
    return String(e);
  };

  const run = async (fn: () => Promise<string>, label: string) => {
    setLoading(true);
    setError(null);
    setOutput(null);
    try {
      const result = await fn();
      setOutput(`=== ${label} ===\n${result}`);
    } catch (e: any) {
      setError(getErrorMessage(e));
    } finally {
      setLoading(false);
    }
  };

  const fetch = async () => {
    setLoading(true);
    setError(null);
    try {
      const data = await advanced.felicaInfo();
      setInfo({ idm: data.idm, pmm: data.pmm });
    } catch (e: any) {
      setError(getErrorMessage(e));
    } finally {
      setLoading(false);
    }
  };

  return (
    <div style={{ maxWidth: '600px' }}>
      <h3>Felica</h3>
      <div style={{ marginBottom: '12px' }}>
        <button onClick={fetch} disabled={loading}>
          {loading ? 'Querying…' : 'Read Felica Tag'}
        </button>
      </div>

      {/* v4.23346: sim from dump file */}
      <div style={{ marginBottom: '12px', padding: '10px', background: 'var(--bg-tertiary)', borderRadius: '6px' }}>
        <label style={{ display: 'block', marginBottom: '4px', fontSize: '13px' }}>
          Dump file (for sim):
        </label>
        <DumpFilePicker
          advanced={advanced}
          value={selectedDump}
          onChange={setSelectedDump}
          disabled={loading}
          placeholder='e.g. hf-felica-0CCBF0CF-dump.bin'
        />
        <button onClick={() => run(() => advanced.felicaSim(selectedDump), 'sim')} disabled={loading || !selectedDump}
          style={{ marginTop: '6px' }}>Simulate FeliCa</button>
      </div>

      {error && (<div style={{ color: 'var(--red-bright)', marginTop: '12px' }}>Error: {error}</div>)}
      {info && (
        <div style={{ marginTop: '16px', fontFamily: 'var(--font-mono)' }}>
          <div>IDm: {info.idm}</div>
          <div>PMm: {info.pmm}</div>
        </div>
      )}
      {output && (
        <div style={{ marginTop: '16px', fontFamily: 'var(--font-mono)', whiteSpace: 'pre-wrap', background: 'var(--bg-tertiary)', padding: '12px', borderRadius: '6px' }}>
          {output}
        </div>
      )}
    </div>
  );
}