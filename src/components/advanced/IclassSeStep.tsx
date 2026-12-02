import { useAdvanced } from '../../hooks/useAdvanced';
import { useState } from 'react';

export function IclassSeStep({ advanced }: { advanced: ReturnType<typeof useAdvanced> }) {
  const [info, setInfo] = useState<null | { uid: string; config: string; card_type: string; credential: string }>(null);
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

  const fetch = async () => {
    setLoading(true);
    setError(null);
    setOutput(null);
    try {
      const data = await advanced.iclassSeInfo();
      setInfo({ uid: data.uid, config: data.config, card_type: data.card_type, credential: data.credential });
      setOutput(data.raw);
    } catch (e: any) {
      setError(getErrorMessage(e));
    } finally {
      setLoading(false);
    }
  };

  return (
    <div style={{ maxWidth: '640px' }}>
      <h3>iCLASS / iCLASS SE Workbench</h3>

      {/* Card Identification & Telemetry */}
      <div style={{ marginBottom: '12px', padding: '10px', background: 'var(--bg-tertiary)', borderRadius: '6px' }}>
        <div style={{ fontSize: '13px', marginBottom: '6px', color: 'var(--green-dim)' }}>Card Identification &amp; Telemetry</div>
        <button onClick={fetch} disabled={loading}>
          {loading ? 'Querying…' : 'Read iCLASS'}
        </button>
        {info && (
          <div style={{ marginTop: '12px', fontFamily: 'var(--font-mono)' }}>
            <div>CSN: {info.uid || '—'}</div>
            {info.card_type && <div>Card Type: {info.card_type}</div>}
            {info.credential && <div>Credential: {info.credential}</div>}
          </div>
        )}
      </div>

      {/* Key Check & Memory Read (Live Card) */}
      <div style={{ marginBottom: '12px', padding: '10px', background: 'var(--bg-tertiary)', borderRadius: '6px' }}>
        <div style={{ fontSize: '13px', marginBottom: '6px', color: 'var(--green-dim)' }}>Key Check &amp; Memory Read (Live Card)</div>
        <div style={{ display: 'flex', flexWrap: 'wrap', gap: '8px' }}>
          <button onClick={() => run(advanced.iclassChk, 'chk')} disabled={loading}>Check Keys (Dictionary)</button>
          <button onClick={() => run(advanced.iclassDump, 'dump')} disabled={loading}>Dump Memory (AA1 Key)</button>
          <button onClick={() => run(advanced.iclassRdbl7, 'rdbl 7')} disabled={loading}>Read Wiegand (Block 7)</button>
        </div>
      </div>

      {/* Advanced Key Recovery (LegRec / LegBrute) */}
      <div style={{ marginBottom: '12px', padding: '10px', background: 'var(--bg-tertiary)', borderRadius: '6px' }}>
        <div style={{ fontSize: '13px', marginBottom: '6px', color: 'var(--amber)' }}>Advanced Key Recovery (LegRec / LegBrute)</div>
        <p style={{ color: 'var(--text-secondary)', fontSize: '12px', margin: '0 0 8px' }}>
          Note: LegRec extracts 24-bit key deltas online; LegBrute is the offline 40-bit solver. Standard keys (AA1/AA2) can be read directly via Check Keys or Dump Memory above.
        </p>
        <button onClick={() => run(advanced.iclassLegbrute, 'legbrute')} disabled={loading}>
          LegBrute
        </button>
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