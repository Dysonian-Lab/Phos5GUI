import { useAdvanced } from '../../hooks/useAdvanced';
import { useState } from 'react';

export function T55xxStep({ advanced }: { advanced: ReturnType<typeof useAdvanced> }) {
  const [output, setOutput] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [configWord, setConfigWord] = useState<string>('');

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
      <h3>LF T55xx Silicon Studio</h3>
      <p style={{ color: 'var(--text-secondary)', fontSize: '13px', marginBottom: '12px' }}>
        T55xx / 5577 rewritable silicon diagnostics, modulation presets and raw register access.
      </p>

      {/* Silicon Diagnostics */}
      <div style={{ marginBottom: '12px', padding: '10px', background: 'var(--bg-tertiary)', borderRadius: '6px' }}>
        <div style={{ fontSize: '13px', marginBottom: '6px', color: 'var(--green-dim)' }}>Silicon Diagnostics</div>
        <div style={{ display: 'flex', flexWrap: 'wrap', gap: '8px' }}>
          <button onClick={() => run(advanced.lfT55xxDetect, 'detect')} disabled={loading}>Detect Silicon</button>
          <button onClick={() => run(advanced.lfT55xxChkPwds, 'chk pwds')} disabled={loading}>Test Default Passwords</button>
          <button onClick={() => run(advanced.lfT55xxWakeup, 'wakeup')} disabled={loading}>Wakeup</button>
        </div>
      </div>

      {/* Block 0 Modulation Presets */}
      <div style={{ marginBottom: '12px', padding: '10px', background: 'var(--bg-tertiary)', borderRadius: '6px' }}>
        <div style={{ fontSize: '13px', marginBottom: '6px', color: 'var(--green-dim)' }}>Block 0 Modulation Presets</div>
        <div style={{ display: 'flex', flexWrap: 'wrap', gap: '8px', marginBottom: '8px' }}>
          <button onClick={() => setConfigWord('00148040')} disabled={loading}>EM410x (RF/64 Manchester)</button>
          <button onClick={() => setConfigWord('00081040')} disabled={loading}>HID Prox (RF/32 FSK2a)</button>
          <button onClick={() => setConfigWord('00080010')} disabled={loading}>Indala (RF/32 PSK1)</button>
        </div>
        <div style={{ fontFamily: 'var(--font-mono)', fontSize: '12px', color: 'var(--green-bright)' }}>
          Block 0 config word: {configWord || '—'}
        </div>
      </div>

      {/* Danger: Raw Block 0 */}
      <div style={{ marginBottom: '12px', padding: '10px', background: 'var(--bg-tertiary)', borderRadius: '6px', border: '1px solid var(--red-bright)' }}>
        <div style={{ fontSize: '13px', marginBottom: '6px', color: 'var(--red-bright)' }}>Danger: Raw Block 0</div>
        <div style={{ display: 'flex', flexWrap: 'wrap', gap: '8px' }}>
          <button onClick={() => run(advanced.lfT55xxSetConfig, 'set config')} disabled={loading}
            style={{ color: 'var(--amber)', border: '1px solid var(--amber)' }}>Set config</button>
          <button onClick={() => run(advanced.lfT55xxDangerraw, 'dangerraw')} disabled={loading}
            style={{ color: 'var(--red-bright)', border: '1px solid var(--red-bright)' }}>Dangerraw</button>
        </div>
        <div style={{ color: 'var(--amber)', fontSize: '11px', marginTop: '6px' }}>
          Raw register writes overwrite the entire Block 0 configuration. Verify the config word above before writing.
        </div>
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