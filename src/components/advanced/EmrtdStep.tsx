import { useAdvanced } from '../../hooks/useAdvanced';
import { useState } from 'react';

export function EmrtdStep({ advanced }: { advanced: ReturnType<typeof useAdvanced> }) {
  const [output, setOutput] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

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

  return (
    <div style={{ maxWidth: '600px' }}>
      <h3>eMRTD (Passport)</h3>
      <p style={{ color: 'var(--text-secondary)', fontSize: '13px', marginBottom: '12px' }}>
        eMRTD v4.23346: PACE-CAM passport reading (info/dump/list/test)
      </p>
      <div style={{ marginBottom: '12px', padding: '10px', background: 'var(--bg-tertiary)', borderRadius: '6px', border: '1px solid var(--amber)', color: 'var(--amber)', fontSize: '12px' }}>
        BAC context: Basic Access Control keys derived from the Machine Readable Zone (MRZ) are required to access encrypted biometric data groups. Without valid BAC keys, the Dump step returns only the unprotected groups.
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', gap: '8px', marginBottom: '12px' }}>
        <button onClick={() => run(advanced.emrtdInfo, 'info')} disabled={loading}>Interrogate Passport (Info)</button>
        <button onClick={() => run(advanced.emrtdDump, 'dump')} disabled={loading}>Dump Data Groups (LDS)</button>
        <button onClick={() => run(advanced.emrtdTest, 'test')} disabled={loading}>Protocol Self-Test</button>
        <button onClick={() => run(advanced.emrtdList, 'list')} disabled={loading}>List Data Groups</button>
      </div>
      {error && (<div style={{ color: 'var(--red-bright)', marginTop: '12px' }}>Error: {error}</div>)}
      {output && (
        <div style={{ marginTop: '16px', fontFamily: 'var(--font-mono)', whiteSpace: 'pre-wrap', background: 'var(--bg-tertiary)', padding: '12px', borderRadius: '6px' }}>
          {output}
        </div>
      )}
    </div>
  );
}