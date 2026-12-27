import { t } from '@app/lib/i18n';
import { describe, expect, it } from 'vitest';
import {
  driveCreateDestinationLabel,
  driveFolderName,
  driveLocationLabel,
} from './location-label';

describe('drive location labels', () => {
  const folders = [
    { id: 'f1', name: 'Product' },
    { id: 'f2', name: 'Specs', parentId: 'f1' },
  ];

  it('labels tabs including starred and trash', () => {
    expect(driveLocationLabel({ kind: 'tab', tab: 'owned' }, folders)).toBe(
      t('drive.myFiles')
    );
    expect(driveLocationLabel({ kind: 'tab', tab: 'recent' }, folders)).toBe(
      t('drive.recent')
    );
    expect(driveLocationLabel({ kind: 'tab', tab: 'shared' }, folders)).toBe(
      t('drive.sharedWithMe')
    );
    expect(driveLocationLabel({ kind: 'tab', tab: 'starred' }, folders)).toBe(
      t('drive.starred')
    );
    expect(driveLocationLabel({ kind: 'tab', tab: 'trash' }, folders)).toBe(
      t('drive.trash')
    );
  });

  it('labels folders and create destinations', () => {
    expect(driveLocationLabel({ kind: 'folder', id: 'f2' }, folders)).toBe(
      'Specs'
    );
    expect(driveLocationLabel({ kind: 'folder', id: null }, folders)).toBe(
      t('drive.driveRoot')
    );
    expect(driveCreateDestinationLabel(undefined, folders)).toBe(
      t('drive.driveRoot')
    );
    expect(driveCreateDestinationLabel('f1', folders)).toBe('Product');
    expect(driveCreateDestinationLabel('missing', folders)).toBe(
      t('drive.kindFolder')
    );
    expect(driveFolderName('f1', folders)).toBe('Product');
    expect(driveFolderName(undefined, folders)).toBeUndefined();
    expect(driveFolderName('missing', folders)).toBeUndefined();
  });
});
