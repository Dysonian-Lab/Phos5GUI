import { useAdvanced } from '../../hooks/useAdvanced';
import { useState } from 'react';

export function NfcStep({ advanced }: { advanced: ReturnType<typeof useAdvanced> }) {
  const [data, setData] = useState<string>('');
  const [ndefPayload, setNdefPayload] = useState<string>('');
  const [ndefType, setNdefType] = useState<'text' | 'uri'>('text');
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
    <div style={{ maxWidth: '640px' }}>
      <h3>NFC &amp; NDEF Workbench</h3>
      <p style={{ color: 'var(--text-secondary)', fontSize: '13px', marginBottom: '12px' }}>
        Read, format and write NDEF records on MIFARE Ultralight / NTAG tags, or preview
        encoded payloads offline.
      </p>

      {/* Section A: Live Tag NDEF Operations (hits the antenna) */}
      <div style={{ marginBottom: '12px', padding: '10px', background: 'var(--bg-tertiary)', borderRadius: '6px' }}>
        <div style={{ fontSize: '13px', marginBottom: '6px', color: 'var(--green-dim)' }}>
          A. Live Tag NDEF Operations (hits antenna)
        </div>
        <div style={{ display: 'flex', gap: '6px', flexWrap: 'wrap', marginBottom: '10px' }}>
          <button onClick={() => run(advanced.mfuNdefread, 'ndefread')} disabled={loading}
            style={{ background: 'var(--bg-void)', fontFamily: 'var(--font-mono)', fontSize: '12px', padding: '4px 12px', cursor: 'pointer', color: 'var(--green-bright)', border: '1px solid var(--green-bright)' }}>
            Read Tag NDEF
          </button>
          <button onClick={() => run(advanced.mfuNdefformat, 'ndefformat')} disabled={loading}
            style={{ background: 'var(--bg-void)', fontFamily: 'var(--font-mono)', fontSize: '12px', padding: '4px 12px', cursor: 'pointer', color: 'var(--amber)', border: '1px solid var(--amber)' }}>
            Format Tag for NDEF
          </button>
        </div>
        <label htmlFor='ndef-payload' style={{ display: 'block', marginBottom: '4px', fontSize: '13px' }}>
          NDEF write payload:
        </label>
        <div style={{ display: 'flex', gap: '6px', marginBottom: '6px' }}>
          <select value={ndefType} onChange={(e) => setNdefType(e.target.value as 'text' | 'uri')}
            style={{ padding: '4px', background: 'var(--bg-void)', color: 'var(--green-bright)', fontFamily: 'var(--font-mono)', fontSize: '12px', border: '1px solid var(--green-dim)' }}>
            <option value='text'>Text</option>
            <option value='uri'>URI / URL</option>
          </select>
          <input id='ndef-payload' type='text' value={ndefPayload} onChange={(e) => setNdefPayload(e.target.value)}
            placeholder={ndefType === 'uri' ? 'e.g. https://example.com' : 'e.g. Hello NDEF'}
            style={{ flex: 1, padding: '4px' }} />
        </div>
        <button onClick={() => run(() => advanced.mfuNdefwrite(ndefPayload), 'ndefwrite')} disabled={loading || !ndefPayload}
          style={{ background: 'var(--bg-void)', fontFamily: 'var(--font-mono)', fontSize: '12px', padding: '4px 12px', cursor: (loading || !ndefPayload) ? 'default' : 'pointer', color: 'var(--green-mid)', border: '1px solid var(--green-mid)' }}>
          Write NDEF {ndefType === 'uri' ? 'URI' : 'Text'}
        </button>
      </div>

      {/* Section B: Offline Payload Preview */}
      <div style={{ marginBottom: '12px', padding: '10px', background: 'var(--bg-tertiary)', borderRadius: '6px' }}>
        <div style={{ fontSize: '13px', marginBottom: '6px', color: 'var(--green-dim)' }}>
          B. NDEF Hex Encoder (Offline Preview)
        </div>
        <label htmlFor='nfc-data' style={{ display: 'block', marginBottom: '4px', fontSize: '13px' }}>
          Data to encode:
        </label>
        <input id='nfc-data' type='text' value={data} onChange={(e) => setData(e.target.value)}
          placeholder='e.g. Hello or hex 48656c6c6f' style={{ width: '100%', padding: '4px' }} />
        <button onClick={() => run(() => advanced.nfcEncode(data), 'encode')} disabled={loading || !data}
          style={{ marginTop: '6px' }}>Encode</button>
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