const MISSION_PREVIEWS: Readonly<Record<string, string>> = {
  'mission-01-bracket-enclosure': '/docs/assets/corner-bracket.png',
  'mission-02-bottle-cage-dovetail': '/docs/assets/dovetail-fit.png',
  'mission-03-wing-propeller-study': '/docs/assets/mission-03-wing-propeller.png',
  'mission-04-gillette-travel-kit': '/docs/assets/mission-04-gillette-kit.png',
  'mission-05-iphone-case-fixture': '/docs/assets/mission-05-iphone-case.png',
  'mission-06-film-scanner': '/docs/assets/mission-06-film-scanner.png',
};

export function campaignRunPreviewSrc(currentStepId: string): string | null {
  const missionId = currentStepId.split('/', 1)[0]?.trim();
  return missionId ? MISSION_PREVIEWS[missionId] ?? null : null;
}
