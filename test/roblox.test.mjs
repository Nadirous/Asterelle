import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { LuauState } from 'luau-web';
import { compileLuau } from '../desktop/roblox-bridge.mjs';
import { defaultRoblox, readRoblox, robloxPlaceId, writeRoblox } from '../desktop/roblox-project.mjs';
import { freshTests, readTests, scenarioFrom, writeTests } from '../src/game-tests.mjs';

test('La place Roblox et le code restent dans le Markdown sans toucher au texte libre',()=>{
  const text='# Place\r\n\r\nÀ voir après le test.\r\n';
  const fields={...defaultRoblox(),place:'https://create.roblox.com/dashboard/creations/experiences/35/places/123/configure'};
  const saved=writeRoblox(text,fields);
  const updated=writeRoblox(saved+'\r\nUne note libre.\r\n',{...fields,module:'NouvelleVersion'});
  assert.equal(readRoblox(saved).place,'123');
  assert.match(updated,/^# Place\r\n\r\nÀ voir après le test\./);
  assert.match(updated,/Une note libre\.\r\n$/);
  assert.equal(readRoblox(updated).module,'NouvelleVersion');
  assert.equal(robloxPlaceId('https://www.roblox.com.faux.tld/games/123'),null);
  assert.equal(robloxPlaceId('https://www.roblox.com/games/9007199254740993'), '9007199254740993');
  assert.throws(()=>readRoblox('```asterelle-roblox\n{"version":33}\n```'),/illisible/);
});

test('Le compilateur vérifie le Luau sans exécuter un module utilisateur',async()=>{
  await compileLuau('local function message(): string return "lucioles" end\nerror("Ce module ne doit pas s’exécuter")\nreturn message');
  await assert.rejects(compileLuau('local ='),/Expected/);
});

test('Les vérifications Studio sont facultatives et conservent leurs objets et attentes',()=>{
  const fields={id:'entrée',name:'Entrée',place:'Carte',steps:'Démarrer',expected:'La porte existe',result:'pending'};
  const manual=scenarioFrom(fields);
  const old=writeTests('# Essais',{...freshTests(),scenarios:[{...manual,studio:undefined}]});
  assert.deepEqual(readTests(old).scenarios,[manual]);
  const automated=scenarioFrom({...fields,studio:'+ Décor/Porte\n- Portes/Modèle caché'});
  const text=writeTests('# Essais',{...freshTests(),scenarios:[automated]});
  assert.deepEqual(readTests(text).scenarios[0].studio,[
    {path:['Décor','Porte'],absent:false},{path:['Portes','Modèle caché'],absent:true},
  ]);
  assert.throws(()=>scenarioFrom({...fields,studio:'Décor//Objet'}),/Explorateur/);
  const replay={platform:'mobile',players:2,commands:[{action:'walk',player:0,seconds:2,path:['Décor','Porte']},
    {action:'jump',player:2,seconds:.5}]};
  const playable=scenarioFrom({...fields,replay});
  assert.deepEqual(readTests(writeTests('# Jeu',{...freshTests(),scenarios:[playable]})).scenarios[0].replay,replay);
  assert.throws(()=>scenarioFrom({...fields,replay:{...replay,players:1}}),/joueur présent/);
});

const studioFixture=`
local buttons, traffic = {}, {}
local running, sourceError, edit = false, false, nil
local counts = {commits=0,cancels=0}
local logListener, logClosed = nil, false
local lastVersion = "applied"
local touched = true
local stagePlayers = {}
local queue = {
  id="7f341ffd-d9d2-4551-a5ab-de7b9fbb638e", title="Jardin nocturne",
  module="Prototype", source="return 42",
}
local function signal()
  return { Connect=function(self,callback) self.run=callback end }
end
local function object(class)
  local node = {
    class=class, Name=class, Activated=signal(), attributes={}, children={},
    SetAttribute=function(self,name,value) self.attributes[name]=value end,
    GetAttribute=function(self,name) return self.attributes[name] end,
    IsA=function(self,name) return self.class==name end,
    FindFirstChild=function(self,name) return self.children[name] end,
    Destroy=function(self) if self.Parent then self.Parent.children[self.Name]=nil end end,
  }
  return setmetatable(node,{
    __newindex=function(self,key,value)
      rawset(self,key,value)
      if key=="Parent" and value and value.children then value.children[self.Name]=self end
      if key=="Text" and self.class=="TextButton" then buttons[value]=self end
      if key=="PlaceholderText" then buttons.code=self end
    end,
  })
end
local storage=object("ServerStorage")
local game = {PlaceId=123,GameId=12,Name="Les lucioles",PlaceVersion=7,services={}}
game.services.HttpService = {
  GenerateGUID=function() return "75f72387-b0c6-437c-ab63-61ba85f42a30" end,
  JSONEncode=function(_,value) return value end,
  JSONDecode=function(_,value) return value end,
  RequestAsync=function(_,request)
    assert(string.match(request.Url,"^http://127%.0%.0%.1:41781/asterelle/v1/"))
    assert(#request.Headers["X-Asterelle-Link"]==64)
    assert(request.Body.place=="123" and request.Body.universe=="12" and request.Body.scenario)
    local route=string.match(request.Url,"/([^/]+)$")
    table.insert(traffic,route)
    if route=="ping" then return {Success=true,Body={pending=queue}} end
    if route=="take" then assert(request.Body.id==queue.id) return {Success=true,Body=queue} end
    assert(route=="result" and request.Body.id==queue.id)
    if request.Body.ok then
      if queue.kind=="audit" then
        local report=request.Body.report
        assert(report.placeVersion==7 and report.stats.objects==1 and report.stats.spawns==0)
        assert(report.stats.frameMs==32 and report.stats.triangles==3000)
        assert(report.viewport[3]==30 and #report.findings==3)
      elseif queue.kind=="scenario" then
        local report=request.Body.report
        assert(report.placeVersion==7 and report.mode=="play" and report.consoleReady)
        assert(#report.checks==3 and report.checks[1].found and not report.checks[2].found and report.checks[3].found)
        assert(#report.console==1 and report.console[1].level=="warning" and report.console[1].text=="Départ en test")
        if queue.replay then
          assert(report.playerCount==2 and report.platform=="mobile" and #report.commands==3)
          assert(report.commands[1].passed and report.commands[2].passed and not report.commands[3].passed)
        end
      else assert(edit==queue.source) end
    else assert(request.Body.error) end
    lastVersion = request.Body.ok and "applied" or "failed"
    return {Success=true,Body={ok=true}}
  end,
}
game.services.RunService = {IsRunning=function() return running end,IsEdit=function() return not running end}
game.services.ServerStorage = storage
local boulder={
  IsA=function(_,kind) return kind=="BasePart" end,
  GetFullName=function() return "Workspace.Rocher" end,
  Anchored=true,CanCollide=true,CanTouch=true,Transparency=1,Size={Magnitude=30},
  Position={X=15,Y=7,Z=12},
}
local function actor(user)
  local root={Position={X=0,Y=0,Z=0},Parent=true}
  local humanoid={Health=100,MoveTo=function(self,point) root.Position={X=point.X,Y=point.Y,Z=point.Z} end}
  return {UserId=user,root=root,humanoid=humanoid,Character={
    FindFirstChild=function(self,name) if name=="HumanoidRootPart" then return root end end,
    FindFirstChildOfClass=function(self,name) if name=="Humanoid" then return humanoid end end,
  }}
end
stagePlayers={actor(10),actor(5)}
game.services.Players={GetPlayers=function() return stagePlayers end}
game.services.UserInputService=setmetatable({}, {__index=function(_,key) if key=="TouchEnabled" then return touched end end})
game.services.Workspace={
  CurrentCamera={CFrame={Position={X=20,Y=21,Z=30}}},
  GetDescendants=function() return {boulder} end,
  FindFirstChild=function(self,name) return name=="Décor" and {FindFirstChild=function(_,key) if key=="Rocher" then return boulder end end} or nil end,
}
game.services.LogService={MessageOut={Connect=function(_,listener)
  logListener=listener
  return {Disconnect=function() logListener=nil; logClosed=true end}
end}}
game.services.StarterGui={GetDescendants=function() return {} end}
game.services.Stats={FrameTime=.032,SceneDrawcallCount=120,SceneTriangleCount=3000}
game.services.ScriptEditorService = {
  UpdateSourceAsync=function(self,destination,transform)
    assert(destination:IsA("ModuleScript") and destination.Parent.Name=="Asterelle_Test")
    if sourceError then error("Écriture simulée indisponible") end
    edit=transform()
    destination.Source=edit
  end,
  GetEditorSource=function(self,source) return source.Source end,
}
game.services.ChangeHistoryService = {
  TryBeginRecording=function() return "record" end,
  FinishRecording=function(self,record,mode) counts[mode]+=1 end,
}
function game:GetService(name) return assert(self.services[name]) end
local plugin = {
  CreateToolbar=function() return {CreateButton=function() return {Click=signal()} end} end,
  CreateDockWidgetPluginGuiAsync=function() return object("Widget") end,
  Unloading=signal(),
}
local Enum={InitialDockState={Right=0},Font={Gotham=0},FinishRecordingOperation={Commit="commits",Cancel="cancels"},
  MessageType={MessageWarning=1,MessageError=2,MessageInfo=3}}
local Instance={new=object}
local UDim2={fromScale=function() return {} end,new=function() return {} end}
local UDim=UDim2
local Color3={fromRGB=function() return {} end}
local DockWidgetPluginGuiInfo={new=function() return {} end}
local Vector2={}
function Vector2.new(x,y)
  return setmetatable({x=x,y=y},{__sub=function(a,b) return {Magnitude=math.sqrt((a.x-b.x)^2+(a.y-b.y)^2)} end})
end
local task={spawn=function() end,wait=function()
  for _,player in ipairs(stagePlayers) do
    if player.humanoid.Jump then
      player.root.Position.Y+=1
      player.humanoid.Jump=false
    end
  end
  if logListener and not logClosed and queue.kind=="scenario" then
    logListener("Information ignorée",Enum.MessageType.MessageInfo)
    if not queue.logged then logListener("Départ en test",Enum.MessageType.MessageWarning); queue.logged=true end
  end
end}
do
__PLUGIN__
end
assert(#traffic==0)
buttons.code.Text="41781." .. string.rep("a",64)
buttons["Relier cette place"].Activated.run()
assert(traffic[1]=="ping" and buttons["Appliquer une version"].Visible)
running=true
buttons["Appliquer une version"].Activated.run()
assert(#traffic==1 and storage:FindFirstChild("Asterelle_Test")==nil)
running=false
buttons["Appliquer une version"].Activated.run()
local folder=assert(storage:FindFirstChild("Asterelle_Test"))
local module=assert(folder:FindFirstChild("Prototype_7f341ffdd9d24551a5abde7b9fbb638e"))
assert(module.Source=="return 42" and counts.commits==1 and lastVersion=="applied")
assert(#traffic==3 and traffic[2]=="take" and traffic[3]=="result")
queue={id="75f72387-b0c6-437c-ab63-61ba85f42a30",title="Deuxième version",module="Prototype",source="return 10"}
sourceError=true
buttons.code.Text="41781." .. string.rep("a",64)
buttons["Relier cette place"].Activated.run()
buttons["Appliquer une version"].Activated.run()
assert(lastVersion=="failed" and folder:FindFirstChild("Prototype_75f72387b0c6437cab6361ba85f42a30")==nil)
assert(module.Source=="return 42" and counts.commits==1 and counts.cancels==1)
queue={id="a02353f9-e129-493b-a162-b5efabaec5dc",title="Départ",kind="audit"}
buttons.code.Text="41781." .. string.rep("a",64)
buttons["Relier cette place"].Activated.run()
buttons["Appliquer une version"].Activated.run()
assert(lastVersion=="applied" and counts.commits==1 and counts.cancels==1)
queue={id="a02353f9-e129-493b-a162-b5efabaec5dc",title="Départ",kind="scenario",checks={
  {path={"Décor","Rocher"},absent=false},{path={"Décor","Porte"},absent=true},{path={"Décor","Rocher"},absent=true},
}}
running=true
buttons.code.Text="41781." .. string.rep("a",64)
buttons["Relier cette place"].Activated.run()
buttons["Appliquer une version"].Activated.run()
assert(lastVersion=="applied" and logClosed and counts.commits==1 and counts.cancels==1)
queue.replay={platform="mobile",players=2,commands={
  {action="walk",player=0,seconds=1,path={"Décor","Rocher"}},
  {action="jump",player=2,seconds=0.5},
  {action="walk",player=1,seconds=0.5,path={"Décor","Porte"}},
}}
queue.logged=false;logClosed=false
buttons.code.Text="41781." .. string.rep("a",64)
buttons["Relier cette place"].Activated.run()
buttons["Appliquer une version"].Activated.run()
assert(lastVersion=="applied" and stagePlayers[1].root.Position.Y==7 and stagePlayers[2].root.Position.Y==8)
touched=false
buttons.code.Text="41781." .. string.rep("a",64)
buttons["Relier cette place"].Activated.run()
buttons["Appliquer une version"].Activated.run()
assert(lastVersion=="failed")
return "ok"
`;

test('Le plugin Luau applique la version sur demande, bloque en lecture et annule une écriture en erreur',async()=>{
  const plugin=await readFile(new URL('../desktop/asterelle-studio.luau',import.meta.url),'utf8');
  const vm=await LuauState.createAsync();
  try {
    const run=vm.loadstring(studioFixture.replace('__PLUGIN__',()=>plugin),'=Studio de test',true);
    assert.deepEqual(await run(),['ok']);
  } finally {vm.destroy();}
});
