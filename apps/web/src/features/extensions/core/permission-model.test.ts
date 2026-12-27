import surfaces from '@rox-one/extension-sdk/surfaces.json';
import { describe, expect, it } from 'vitest';
import { permissionName } from '../components/permission-text';
import { byReach, permissionReach, readScope } from './permission-model';
import type { PermissionSpec } from './types';

const spec = (capability: string): PermissionSpec => ({
  capability,
  title: { en: capability },
  access: 'read',
  scope: 'team',
  required: true,
  reason: { en: '' },
});

describe('permissions in words', () => {
  it('explains every capability the platform has', () => {
    const ids = surfaces.capabilities.map(({ capability }) => capability);
    expect(ids.length).toBeGreaterThan(0);
    for (const id of ids) {
      expect(permissionReach(id), id).not.toBe('unknown');
      expect(permissionName(spec(id), 'en'), id).not.toBe(id);
    }
  });

  it('keeps the name of a capability it does not know and lists it first', () => {
    expect(permissionName(spec('robots.drive'), 'en')).toBe('robots.drive');
    const order = byReach(
      ['tasks.read', 'tasks.write', 'process.launch', 'robots.drive'],
      (capability) => capability
    );
    expect(order).toEqual([
      'robots.drive',
      'process.launch',
      'tasks.write',
      'tasks.read',
    ]);
  });
});

describe('readScope', () => {
  it('reads a bare kind with the names the manifest declared', () => {
    expect(readScope('hosts', ['api.example.com'])).toEqual({
      kind: 'hosts',
      names: ['api.example.com'],
    });
  });

  it('prefers the hosts of the granted scope over the declared ones', () => {
    const granted = JSON.stringify({
      kind: 'hosts',
      patterns: ['granted.example.com'],
      ports: [443],
    });
    expect(readScope(granted, ['declared.example.com']).names).toEqual([
      'granted.example.com',
    ]);
  });

  it('leaves a scope it cannot read unnamed instead of guessing', () => {
    expect(readScope('{broken').kind).toBeUndefined();
    expect(readScope('{"kind":"galaxy"}').kind).toBeUndefined();
  });
});
