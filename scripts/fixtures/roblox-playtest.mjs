import assert from 'node:assert/strict';
import { LuauState, Mutable } from 'luau-web';

// Move HTTP values across the WASM boundary, where JS objects are table proxies.
function fromLuau(value) {
  if (!value || typeof value.keys!=='function') return value;
  const keys=value.keys();
  if(keys.every(key=>Number.isSafeInteger(key)&&key>=1&&key<=keys.length)) {
    return Array.from({length:keys.length},(_,index)=>fromLuau(value.get(index+1)));
  }
  return Object.fromEntries(keys.map(key=>[key,fromLuau(value.get(key))]));
}
function wire(value) {
  if (value===null||typeof value!=='object') return value??undefined;
  const keys=Object.keys(value);
  return Mutable(new Map([['length',keys.length],...keys.map((key,index)=>[index+1,Mutable({
    key:Array.isArray(value)?Number(key)+1:key,value:wire(value[key]),
  })])]));
}

const services = `
local function fromWire(packet)
    if type(packet) ~= "table" then return packet end
    local decoded = {}
    for index = 1, packet.length do
        local item = packet[index]
        decoded[item.key] = fromWire(item.value)
    end
    return decoded
end
local buttons, listener, announced, running, touch = {}, nil, false, true, true
local playing = 2
local scene = {X = 12, Y = 4, Z = -5}
local function event()
    return {Connect = function(self, callback) self.run = callback end}
end
local function actor(user)
    local root = {Position = {X = 0, Y = 0, Z = 0}, Parent = true}
    local humanoid = {Health = 100, MoveTo = function(self, point) self.destination = point end}
    return {UserId = user, root = root, human = humanoid, Character = {
        FindFirstChild = function(_, name) if name == "HumanoidRootPart" then return root end end,
        FindFirstChildOfClass = function(_, name) if name == "Humanoid" then return humanoid end end,
    }}
end
local actors = {actor(22), actor(11)}
local Enum = {InitialDockState = {Right = 1}, Font = {Gotham = 1}, MessageType = {MessageError = 1, MessageWarning = 2}}
local helper = {new = function() return {} end}
local UDim, UDim2, Color3, DockWidgetPluginGuiInfo = helper, {new = helper.new, fromScale = helper.new}, {fromRGB = helper.new}, helper
local Vector2 = {new = function(x, y)
    return setmetatable({x = x, y = y}, {__sub = function(a, b) return {Magnitude = math.sqrt((a.x-b.x)^2+(a.y-b.y)^2)} end})
end}
local marker = {IsA = function(_, kind) return kind == "BasePart" end, Position = scene}
local decor = {FindFirstChild = function(_, name) if name == "Porte" then return marker end end}
local world = {FindFirstChild = function(_, name) if name == "Décor" then return decor end end}
local gameServices = {
    HttpService = {
        GenerateGUID = function() return "cbbabad9-98a3-4f69-be09-4823583f92de" end,
        JSONEncode = function(_, data) return data end,
        JSONDecode = function(_, data) return fromWire(data) end,
        RequestAsync = function(_, request) return studioRequest(request) end,
    },
    RunService = {IsRunning = function() return running end, IsEdit = function() return not running end},
    ServerStorage = {}, ScriptEditorService = {}, ChangeHistoryService = {},
    UserInputService = setmetatable({}, {__index = function(_, key) if key == "TouchEnabled" then return touch end end}),
    Players = {GetPlayers = function() return table.move(actors, 1, playing, 1, {}) end},
    Workspace = world,
    LogService = {MessageOut = {Connect = function(_, observer)
        listener, announced = observer, false
        return {Disconnect = function() listener = nil end}
    end}},
}
local game = {PlaceId = 314159, GameId = 31415, PlaceVersion = 2, Name = "Lucioles dans Studio", GetService = function(_, name)
    return assert(gameServices[name], name)
end}
local Instance = {new = function(class)
    return setmetatable({Activated = event()}, {__newindex = function(node, key, value)
        rawset(node, key, value)
        if class == "TextButton" and key == "Text" then buttons[value] = node end
        if class == "TextBox" and key == "PlaceholderText" then buttons.code = node end
    end})
end}
local plugin = {
    CreateToolbar = function() return {CreateButton = function() return {Click = event()} end} end,
    CreateDockWidgetPluginGuiAsync = helper.new,
    Unloading = event(),
}
local slept = 0
local task = {spawn = function() end, wait = function(seconds)
    slept += seconds
    for _, avatar in ipairs(actors) do
        if avatar.human.destination then
            local point = avatar.human.destination
            avatar.root.Position = {X = point.X, Y = point.Y, Z = point.Z}
            avatar.human.destination = nil
        end
        if avatar.human.Jump then
            avatar.root.Position.Y += 1
            avatar.human.Jump = false
        end
    end
    if listener and not announced then
        listener("Lanternes absentes dans cette version.", Enum.MessageType.MessageWarning)
        announced = true
    end
end}
`;

// Load the exact Luau that the desktop app exported inside the plugin XML.
export async function playtestStudio(xml,code,observe=()=>{}) {
  const [port,token]=code.split('.');
  const base='http://127.0.0.1:'+port+'/asterelle/v1/';
  const xmlChars={'&amp;':'&','&lt;':'<','&gt;':'>','&quot;':'"','&#39;':"'",'&apos;':"'"};
  const plugin=xml.match(/<ProtectedString name="Source">([\s\S]+?)<\/ProtectedString>/)[1]
    .replace(/&(?:amp|lt|gt|quot|apos|#39);/g,entity=>xmlChars[entity]);
  const vm=await LuauState.createAsync({studioRequest:async request=>{
    const {Url,Method,Headers,Body}=fromLuau(request);
    assert.ok(Url.startsWith(base));
    assert.equal(Method,'POST');
    assert.equal(Headers['X-Asterelle-Link'],token);
    const route=Url.slice(base.length);
    assert.ok(['ping','take','result'].includes(route));
    const response=await fetch(Url,{method:Method,headers:Headers,body:JSON.stringify(Body)});
    observe(route,Body,response.status);
    return Mutable({Success:response.ok,Body:wire(await response.json())});
  }});
  try {
    const [studio]=await vm.loadstring(services+'\ndo\n'+plugin+`
end
return {
  pair = function(value) buttons.code.Text = value; buttons["Relier cette place"].Activated.run() end,
  launch = function() buttons["Appliquer une version"].Activated.run() end,
  settings = function(isRunning, isTouch, players)
    running, touch, playing = isRunning, isTouch, players
    actors = {actor(22), actor(11)}
    slept = 0
  end,
  observed = function() return slept, actors[1].root.Position.Y, actors[2].root.Position.Y, listener == nil end,
}`, '=Asterelle Studio', true)();
    return {
      pair:()=>studio.get('pair')(code), launch:()=>studio.get('launch')(),
      settings:(...args)=>studio.get('settings')(...args), observed:()=>studio.get('observed')(),
      close:()=>vm.destroy(), id:'cbbabad9-98a3-4f69-be09-4823583f92de',
    };
  } catch(error) {vm.destroy();throw error;}
}
