export type AppearanceLook = 'system' | 'light' | 'dark';
export type GlassStyle = 'frosted' | 'liquid';
export type TabsLayout = 'left' | 'right' | 'top' | 'icons';
export type HomeThemeKind =
  | 'off'
  | 'orbitalEclipse'
  | 'orbitalZenith'
  | 'orbitalTerracotta'
  | 'orbitalLunar'
  | 'horizonBlue'
  | 'openRoad'
  | 'desertHighway'
  | 'coastalCliffs'
  | 'mountainLake'
  | 'riceTerraces'
  | 'northernLights'
  | 'saturnRise'
  | 'moonscape'
  | 'cityAtNight'
  | 'monsoonForest'
  | 'alpineDawn'
  | 'sakuraBloom'
  | 'deepOcean'
  | 'cyberpunkGrid'
  | 'volcanicEmber'
  | 'auroraMesh'
  | 'goldenHour'
  | 'paperEditorial'
  | 'stickers'
  | 'solid'
  | 'gradient'
  | 'custom';

export type SearchEngineKind =
  | 'google'
  | 'duckDuckGo'
  | 'bing'
  | 'brave'
  | 'ecosia'
  | 'kagi'
  | 'custom';

export type AiProviderKind =
  | 'local'
  | 'anthropic'
  | 'openAi'
  | 'gemini'
  | 'openRouter'
  | 'ollama'
  | 'lmStudio';

export interface ProxySettingsValue {
  mode: 'system' | 'none' | 'manual' | string;
  host: string;
  port: number;
  username?: string | null;
  bypassLocal: boolean;
}

export interface AppSettings {
  welcomed: boolean;
  confirmBeforeQuitting: boolean;
  downloadsFolder: string;
  askWhereToSave: boolean;
  alwaysShowDownloadsButton: boolean;
  showScreenshotsInDownloads: boolean;
  downloadsOpening: 'popover' | 'tab' | string;
  folderSyncEnabled: boolean;
  folderSyncPath?: string | null;
  updatesAutoInstall: boolean;
  showUpdateReady: boolean;

  look: AppearanceLook;
  darkenLightPages: boolean;
  darkenPaused: boolean;
  tabsLayout: TabsLayout;
  sidebarWidth: number;
  sidebarHidesUntilEdge: boolean;
  slideColumn: boolean;
  foldToIconsOnly: boolean;
  pageAsCard: boolean;
  keepCardInFullScreen: boolean;
  alwaysShowAddressBar: boolean;
  glassEnabled: boolean;
  glassStyle: GlassStyle;
  glassClear: number;
  glassGrain: number;
  splitOpensSearch: boolean;
  newTabOpensOmnibox: boolean;
  sidebarFooterHomeBookmarks: boolean;
  liquidGlassTab: boolean;
  roomyTabs: boolean;
  hideBackButton: boolean;
  hideForwardButton: boolean;
  hideReloadButton: boolean;
  hideFoldButton: boolean;
  hideBookmarksButton: boolean;
  hideProfileButton: boolean;
  showSidebarPlayer: boolean;
  highContrastTabText: boolean;
  showReadingProgress: boolean;
  showPinUnreadCounts: boolean;
  tabsGiveOnPress: boolean;
  showBookmarksBar: boolean;
  savePowerInLowPowerMode: boolean;
  reduceAnimations: boolean;

  homeTheme: HomeThemeKind;
  homeStickerPack: string;
  homeGradientPreset: string;
  homeSolidHex: string;
  homeGradientHexA: string;
  homeGradientHexB: string;
  homeGradientAngle: number;
  homeIntensity: number;
  homeDensity: number;
  homeScale: number;
  showHomeBookmarksGrid: boolean;
  showHomeSiteTiles: boolean;

  sleepIdleTabs: boolean;
  sleepPace: string;
  performanceProfile?: 'balanced' | 'lowMemory' | 'maxSpeed';
  dimSleepingTabs: boolean;
  autoCloseTabsAfter: string;
  showTabShortcutNumbers: boolean;
  showAddressOnActiveTab: boolean;

  searchEngine: SearchEngineKind;
  customSearchTemplate: string;
  customSuggestTemplate: string;
  engineSuggests: boolean;

  floatingVideoStyle: string;
  autoFloatVideo: string;
  meetPictureInPicture: boolean;
  videosWaitForClick: boolean;
  spaceAndArrowsControlVideos: boolean;
  enableSiteStyles: boolean;
  translateTargetLanguage: string;

  spacesEnabled: boolean;
  commandNumbersSwitchSpaces: boolean;
  sendLinksToSpaceEnabled: boolean;
  spaceLinkRoutes: SpaceRoute[];

  offerToSavePasswords: boolean;
  fillSignIns: boolean;
  askWindowsHelloBeforeFilling: boolean;
  passkeysEnabled: boolean;

  shieldEnabled: boolean;
  shieldDisabledHosts: string[];
  duskDisabledHosts: string[];
  preventCrossSiteTracking: boolean;
  removeClickTrackers: boolean;
  sendGlobalPrivacyControl: boolean;
  tryHttpsFirst: boolean;
  blockMixedContent?: boolean;
  clipboardAutoClearSecs?: number;
  cloudSyncEnabled?: boolean;
  cloudSyncEndpoint?: string;
  cloudSyncAuto?: boolean;
  cloudSyncProfile?: boolean;
  cloudSyncPasswords?: boolean;
  cloudSyncSpacesBookmarks?: boolean;
  cloudSyncHistoryRules?: boolean;
  allowSitesToAskNotifications: boolean;
  proxy: ProxySettingsValue;

  aiEnabled: boolean;
  aiProvider: AiProviderKind;
  aiSelectedModels: Record<string, string>;
  localAiServerUrl: string;
  showSidePanel: boolean;
  sidePanelWidth: number;
  sidePanelCurrentUrl?: string | null;

  floatingNewTabField: boolean;
  fieldCenteredOnWindow: boolean;
  fieldHidesPage: boolean;
  globalLauncherEnabled: boolean;
  globalLauncherShortcut: string;
  peekLinks: boolean;
  peekClickGesture: string;
  altClickOpensSplit: boolean;
  showHoveredLinkBubble: boolean;
  developerModeLocalSites: boolean;
  codingAgentsEnabled: boolean;
  devtoolsDocked?: boolean;
  devtoolsWidth?: number;
  mcpServerEnabled?: boolean;
  mcpPort?: number;
  mcpRequireAuth?: boolean;
  mcpAuthToken?: string;
  remoteDebuggingEnabled?: boolean;
  remoteDebuggingPort?: number;
  memberFirstName?: string;
  memberAge?: string;
  memberRole?: string;
  memberIdNumber?: string;
  [key: string]: unknown;
}

export interface Space {
  id: string;
  name: string;
  colourHex: string;
  icon: string;
  sharesSignIns: boolean;
  profileId: string;
  contrastLevel: number;
  homeTheme?: HomeThemeKind | null;
}

export interface Profile {
  id: string;
  name: string;
  homeBookmarkFolder?: string | null;
}

export interface TabItem {
  id: string;
  spaceId: string;
  url: string;
  title: string;
  customName?: string | null;
  isPrivate: boolean;
  isPinned: boolean;
  isPinRow: boolean;
  pinFolderId?: string | null;
  groupId?: string | null;
  splitId?: string | null;
  isSleeping: boolean;
  isMuted: boolean;
  isPlayingAudio: boolean;
  readProgress: number;
  unreadCount: number;
  internalPage: string;
  isLoading?: boolean;
  canGoBack?: boolean;
  canGoForward?: boolean;
  isReaderMode?: boolean;
  loadError?: string | null;
}

export interface TabGroup {
  id: string;
  name: string;
  collapsed: boolean;
  colourHex: string;
  parentId?: string | null;
  spaceId?: string | null;
}

export interface TabSplit {
  id: string;
  tabIds: string[];
  axis: 'horizontal' | 'vertical';
  sizes: number[];
  focusedTabId?: string | null;
}

export interface FeedItem {
  id: string;
  title: string;
  link: string;
}

export interface PinFolder {
  id: string;
  spaceId: string;
  name: string;
  parentId?: string | null;
  collapsed: boolean;
  feedUrl?: string | null;
  items: FeedItem[];
}

export interface BookmarkNode {
  id: string;
  title: string;
  url?: string | null;
  children: BookmarkNode[];
}

export interface HistoryVisit {
  url: string;
  key: string;
  title: string;
  count: number;
  lastVisitedUtc: string;
}

export interface ArchivedTab {
  id: string;
  url: string;
  title: string;
  closedUtc: string;
  spaceId: string;
}

export type DownloadState =
  | 'downloading'
  | 'pausing'
  | 'paused'
  | 'resuming'
  | 'completed'
  | 'failed'
  | 'cancelled'
  | 'stalled';

export interface DownloadEntry {
  id: string;
  fileName: string;
  sourceUrl: string;
  destinationPath: string;
  completedBytes: number;
  totalBytes: number;
  state: DownloadState;
  errorDescription?: string | null;
  startedUtc: string;
  isScreenshot: boolean;
}

export interface SpaceRoute {
  site: string;
  spaceId: string;
  matchMode: 'contains' | 'equals' | 'startsWith' | 'endsWith';
}

export interface VeilRule {
  id: string;
  host: string;
  selector: string;
  label: string;
}

export interface SiteStyle {
  host: string;
  css: string;
  enabled: boolean;
}

export interface SitePermissionRecord {
  origin: string;
  camera: 'ask' | 'allow' | 'block';
  microphone: 'ask' | 'allow' | 'block';
  location: 'ask' | 'allow' | 'block';
  notifications: 'ask' | 'allow' | 'block';
  popups: 'ask' | 'allow' | 'block';
}

export interface KeywordShortcut {
  id: string;
  keyword: string;
  template: string;
}

export interface SearchSite {
  name: string;
  host: string;
  template: string;
  aliases: string[];
}

export interface CredentialSummary {
  id: string;
  host: string;
  username: string;
  createdUtc: string;
  lastUsedUtc: string;
}

export interface UserContactCard {
  fullName: string;
  email: string;
  phone: string;
  streetAddress: string;
  city: string;
  state: string;
  postalCode: string;
  country: string;
}

export interface ExtensionInfo {
  id: string;
  name: string;
  version: string;
  description: string;
  enabled: boolean;
  pinned: boolean;
  allowInPrivate: boolean;
  fromStore: boolean;
  installPath: string;
  siteAccessMode: string;
  permissions: string[];
  errorMessage?: string | null;
}

export interface RememberedAgent {
  clientName: string;
  executablePath: string;
  signerName?: string | null;
  canSeeOpenTabs: boolean;
  suspended: boolean;
}

export interface PendingConsentModal {
  requestId: string;
  clientName: string;
  executablePath: string;
  isSigned?: boolean;
  signerName?: string | null;
  verificationStatus?: string;
  actionSummary?: string;
}

export interface MeetingItem {
  id: string;
  spaceId: string;
  title: string;
  startUtc: string;
  callUrl: string;
  notesUrl: string;
  agenda: string;
}

export interface SplitPreset {
  id: string;
  spaceId: string;
  name: string;
  urls: string[];
  sizes: number[];
}

export interface DeckSlide {
  title: string;
  bullets: string[];
  note: string;
}

export interface PresentationDeck {
  id: string;
  spaceId: string;
  title: string;
  subtitle: string;
  accentHex: string;
  slides: DeckSlide[];
  createdUtc: string;
}

export interface CommandDto {
  id: string;
  title: string;
  section: string;
  defaultShortcut: string;
  effectiveShortcut: string;
}

export interface DetectedBrowserProfile {
  id: string;
  name: string;
  path: string;
}

export interface DetectedBrowser {
  browserName: string;
  profiles: DetectedBrowserProfile[];
}

export interface ImportPreview {
  bookmarksCount: number;
  historyCount: number;
  passwordsCount: number;
}

export interface AiChatMessage {
  role: 'user' | 'assistant' | 'system';
  content: string;
}

export interface MediaPlayerInfo {
  tabId: string;
  title: string;
  url: string;
  isPlaying: boolean;
  isMuted: boolean;
}

export interface OfficialSwatch {
  theme: string;
  name: string;
  hex: string;
  secondary: string;
}

export interface ReleaseDto {
  version: string;
  build: string;
  downloadUrl?: string | null;
  htmlUrl?: string | null;
  assetName?: string | null;
  notes?: string | null;
}

export interface SuggestedLinkRule {
  site?: string;
  host?: string;
  spaceId: string;
  spaceName: string;
}

export interface BrowserStateSnapshot {
  version: string;
  settings: AppSettings;
  profiles: Profile[];
  activeProfileId: string;
  spaces: Space[];
  activeSpaceId: string;
  resolvedWash: { startHex: string; endHex: string; opacity: number };
  officialSwatches: OfficialSwatch[];
  tabs: TabItem[];
  activeTabId?: string | null;
  pinFolders: PinFolder[];
  tabGroups: TabGroup[];
  splits: TabSplit[];
  meetings: MeetingItem[];
  splitPresets: SplitPreset[];
  decks: PresentationDeck[];
  suggestedLinkRule?: SuggestedLinkRule | null;
  bookmarks: BookmarkNode;
  history: HistoryVisit[];
  archive: ArchivedTab[];
  downloads: DownloadEntry[];
  veilRules: VeilRule[];
  siteStyles: SiteStyle[];
  sitePermissions: SitePermissionRecord[];
  searchSites: SearchSite[];
  keywords: KeywordShortcut[];
  extensions: ExtensionInfo[];
  contactCard: UserContactCard;
  shortcutOverrides: Record<string, string>;
  commands: CommandDto[];
  detectedBrowsers: DetectedBrowser[];
  importPreview?: ImportPreview | null;
  credentialsSummary: CredentialSummary[];
  revealedCredentials: Record<string, string>;
  trustedAgents: RememberedAgent[];
  aiKeysConfigured: Record<string, boolean>;
  blockedCounts: Record<string, number>;
  aiMessages: AiChatMessage[];
  aiStreaming: boolean;
  aiStreamBuffer: string;
  aiPageContext: { title: string; url: string; injectionWarning: boolean };
  sidebarFolded: boolean;
  sidebarRevealed: boolean;
  duskPaused: boolean;
  curtainActive: boolean;
  mediaPlayer?: MediaPlayerInfo | null;
  agentSessionCount: number;
  livePreviewDataUrl?: string | null;
  peekUrl?: string | null;
  peekTitle: string;
  devtoolsTabs?: string[];
  modalOpen?: string | null;
  findBarOpen: boolean;
  findQuery: string;
  devBarOpen: boolean;
  styleEditorOpen: boolean;
  hoveredLink?: string | null;
  transientToast?: string | null;
  consentQueue: PendingConsentModal[];
  latestRelease?: ReleaseDto | null;
  updateStatus: string;
  updateError?: string | null;
  updateLastChecked?: string | null;
  updateReadyToInstall: boolean;
  isDefaultBrowser: boolean;
  isWindowsHelloAvailable: boolean;
  arcPresetActive: boolean;
  isFullscreen: boolean;
  isMaximized: boolean;
  syncStatus: { lastSynced?: string | null; lastError?: string | null; otherDevices: string[] };
  cloudSync?: CloudSyncStatus;
  cloudSaveCodeReveal?: string | null;
  recentTabOrder: string[];
  mcpRuntime?: {
    listeningPort?: number | null;
    error?: string | null;
    requestCount?: number;
    remoteDebugActivePort?: number | null;
    remoteDebugEngine?: string;
    executablePath?: string;
    os?: string;
  };
  detectedMedia?: DetectedMediaItem[];
  capturedScreenshot?: ActiveScreenshotCapture | null;
}

export interface DetectedMediaItem {
  url: string;
  kind: 'video' | 'audio' | 'stream' | 'image' | string;
  ext: string;
  title: string;
  resolution: string;
}

export interface ActiveScreenshotCapture {
  id: string;
  mode: string;
  dataUrl: string;
  fileName: string;
  savedPath: string;
  capturedUtc: string;
  tabTitle: string;
}

export interface ConnectedDeviceRecord {
  deviceId: string;
  deviceName: string;
  platform: string;
  engine: string;
  lastSeenUtc: string;
}

export interface CloudSyncStatus {
  configured: boolean;
  signedIn: boolean;
  pendingConfirmation: boolean;
  envelopeInitialized: boolean;
  unlocked: boolean;
  syncing: boolean;
  email?: string | null;
  endpoint: string;
  revision: number;
  keyId?: string | null;
  lastSynced?: string | null;
  lastError?: string | null;
  lastDevice?: string | null;
  hasSecurityQuestions?: boolean;
  securityQuestions?: string[];
  connectedDevices?: ConnectedDeviceRecord[];
  effectiveEndpoint?: string;
  hasCustomEndpoint?: boolean;
  defaultEndpointConfigured?: boolean;
  deviceId?: string;
  deviceName?: string;
}

export interface OmniboxResult {
  kind:
    | 'openTab'
    | 'pinnedTab'
    | 'bookmark'
    | 'visited'
    | 'search'
    | 'siteSearch'
    | 'suggested'
    | 'command';
  title: string;
  subtitle?: string | null;
  target: string;
  tabId?: string | null;
  commandId?: string | null;
}

export type ModalKind =
  | 'omnibox'
  | 'switcher'
  | 'spaces'
  | 'meetings'
  | 'decks'
  | 'themes'
  | 'profiles'
  | 'linkrules'
  | 'sitecontrol'
  | 'downloads'
  | 'peek'
  | 'welcome'
  | 'consent'
  | 'quit'
  | 'mainmenu'
  | 'capture'
  | 'media'
  | null;
