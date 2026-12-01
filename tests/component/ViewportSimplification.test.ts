import { render, screen } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';

import ParamPanelMeshTab from '../../src/lib/components/ParamPanelMeshTab.svelte';
import { campaignRunPreviewSrc } from '../../src/lib/projects/campaignCardPreview';

describe('ParamPanelMeshTab and campaign card previews', () => {
  it('renders only display toggles without ORBIT/SELECT/MEASURE interaction mode buttons', () => {
    render(ParamPanelMeshTab, {
      props: {
        outlineEnabled: true,
        topologyMode: 'mesh',
      },
    });

    expect(screen.getByRole('button', { name: 'OUTLINE' })).toBeTruthy();
    expect(screen.getByRole('button', { name: /TOPOLOGY:/ })).toBeTruthy();
    expect(screen.queryByRole('button', { name: 'ORBIT' })).toBeNull();
    expect(screen.queryByRole('button', { name: 'SELECT' })).toBeNull();
    expect(screen.queryByRole('button', { name: 'MEASURE' })).toBeNull();
  });

  it('maps every campaign mission step id to an existing published preview PNG path', () => {
    expect(campaignRunPreviewSrc('mission-01-bracket-enclosure/worked-bracket')).toBe('/docs/assets/corner-bracket.png');
    expect(campaignRunPreviewSrc('mission-02-bottle-cage-dovetail/clamp')).toBe('/docs/assets/dovetail-fit.png');
    expect(campaignRunPreviewSrc('mission-03-wing-propeller-study/wing-tip')).toBe('/docs/assets/mission-03-wing-propeller.png');
    expect(campaignRunPreviewSrc('mission-04-gillette-travel-kit/shell')).toBe('/docs/assets/mission-04-gillette-kit.png');
    expect(campaignRunPreviewSrc('mission-05-iphone-case-fixture/phone-shell')).toBe('/docs/assets/mission-05-iphone-case.png');
    expect(campaignRunPreviewSrc('mission-06-film-scanner/rail-fit')).toBe('/docs/assets/mission-06-film-scanner.png');
  });
});
