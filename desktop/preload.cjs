const { contextBridge, ipcRenderer } = require('electron');
const invoke = name => (...args) => ipcRenderer.invoke(name,...args);
const subscribe = name => listener => {
  const wrapped = (_event,value) => listener(value);
  ipcRenderer.on(name,wrapped);
  return () => ipcRenderer.removeListener(name,wrapped);
};
contextBridge.exposeInMainWorld('asterelle',Object.freeze({
  integratedTitle:process.argv.includes('--asterelle-integrated-title'),openWindowMenu:invoke('window:menu'),
  read:invoke('vault:read'), searchNotes:invoke('vault:search'), choose:invoke('vault:choose'), demo:invoke('vault:demo'), courses:invoke('vault:courses'),
  returnCourses:invoke('vault:return-courses'),
  noteSupport:invoke('vault:note-support'), save:invoke('vault:save'), onVaultChange:subscribe('vault:changed'),
  separateVault:invoke('vault:separate'), recoveryStatus:invoke('recovery:status'),
  backupStatus:invoke('backups:status'), backupConfigure:invoke('backups:configure'), backupNow:invoke('backups:now'),
  backupStop:invoke('backups:stop'), backupRestore:invoke('backups:restore'),
  calendarStatus:invoke('calendar-oauth:status'), calendarConnect:invoke('calendar-oauth:start'), calendarEvents:invoke('calendar-oauth:list'),
  calendarDisconnect:invoke('calendar-oauth:disconnect'),
  move:invoke('vault:move'), trash:invoke('vault:trash'), folder:invoke('vault:folder'),
  projectFiles:invoke('project:files'), trashProjectFile:invoke('project:trash-file'), trashProject:invoke('project:trash'),
  openEngineProject:invoke('engine:open-project'),
  shareLocal:invoke('team-share:local'), shareInvite:invoke('team-share:invite'), shareRevoke:invoke('team-share:revoke'),
  shareJoin:invoke('team-share:join'), shareRemote:invoke('team-share:remote'),
  transcribe:invoke('voice:transcribe'),
  settings:invoke('settings:read'), shortcut:invoke('settings:shortcut'), secret:invoke('settings:secret'),
  send:invoke('assistant:send'), cancel:invoke('assistant:cancel'), test:invoke('assistant:test'),
  connector:invoke('connector:read'), attachment:invoke('file:attachment'), exportFile:invoke('file:export'),
  agents:invoke('agents:state'), connectAgents:invoke('agents:connect'), stopAgents:invoke('agents:stop'),
  copyAgentCommand:invoke('agents:copy'), copyAgentMission:invoke('agents:copy-mission'), onAgents:subscribe('agents:update'),
  claudeState:invoke('claude:state'), claudeFolder:invoke('claude:folder'), claudeWorkspace:invoke('claude:workspace'),
  claudeSubfolders:invoke('claude:subfolders'), claudeSend:invoke('claude:send'),
  claudeConnection:invoke('claude:connection'), claudeInstall:invoke('claude:install'), claudeLogin:invoke('claude:login'),
  claudeLoginOpen:invoke('claude:login-open'), claudeLoginCode:invoke('claude:login-code'), claudeLoginCancel:invoke('claude:login-cancel'),
  claudeHelp:invoke('claude:help'), claudePick:invoke('claude:pick'), onClaudeConnection:subscribe('claude:connection-update'),
  claudeInterrupt:invoke('claude:interrupt'), claudeDecide:invoke('claude:decide'), claudeClose:invoke('claude:close'), onClaude:subscribe('claude:update'),
  studioState:invoke('studio:state'),studioStart:invoke('studio:start'),studioStop:invoke('studio:stop'),studioCopy:invoke('studio:copy'),
  studioPrepare:invoke('studio:prepare'),studioAudit:invoke('studio:audit'),studioScenario:invoke('studio:scenario'),studioWithdraw:invoke('studio:withdraw'),
  studioScenarioCapture:invoke('studio:scenario-capture'),
  studioHelp:invoke('studio:help'),onStudio:subscribe('studio:update'),
  listAssets:invoke('assets:scan'),saveGeneratedAsset:invoke('assets:save-generated'),assetPreview:invoke('assets:preview'),assetSearch:invoke('assets:search'),assetBlender:invoke('assets:blender'),openAssetLink:invoke('assets:open'),
  listBuilds:invoke('release:list'),readBuild:invoke('release:read'),checkReleaseFiles:invoke('release:check-files'),
  discordPrepare:invoke('release:discord-prepare'),discordSend:invoke('release:discord-send'),discordCancel:invoke('release:discord-cancel'),
  listSnapshots:invoke('snapshot:list'),createSnapshot:invoke('snapshot:create'),compareSnapshot:invoke('snapshot:compare'),
  diffSnapshot:invoke('snapshot:text'),verifySnapshot:invoke('snapshot:verify'),exportSnapshot:invoke('snapshot:portable'),
  restoreSnapshot:invoke('snapshot:restore'),verifyTransfer:invoke('snapshot:transfer'),
  onChunk:subscribe('assistant:chunk'), onCapture:subscribe('capture:open'), onVisibility:subscribe('window:visibility'),
}));
