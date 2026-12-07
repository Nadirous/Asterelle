-- Asterelle Studio. Installer comme plugin local depuis Roblox Studio.
if not plugin then return end

local Http = game:GetService("HttpService")
local Run = game:GetService("RunService")
local Storage = game:GetService("ServerStorage")
local Editor = game:GetService("ScriptEditorService")
local History = game:GetService("ChangeHistoryService")
local toolbar = plugin:CreateToolbar("Asterelle")
local open = toolbar:CreateButton("AsterelleStudio", "Relier une place de test à Asterelle", "", "Asterelle")
local info = DockWidgetPluginGuiInfo.new(Enum.InitialDockState.Right, false, false, 345, 296, 260, 250)
local widget = plugin:CreateDockWidgetPluginGuiAsync("AsterelleTestPlaceV1", info)
widget.Title = "Asterelle · Place de test"
local frame = Instance.new("Frame")
frame.Size = UDim2.fromScale(1, 1)
frame.BackgroundColor3 = Color3.fromRGB(28, 24, 42)
frame.Parent = widget
local spacing = Instance.new("UIListLayout")
spacing.Padding = UDim.new(0, 7)
spacing.Parent = frame
local padding = Instance.new("UIPadding")
padding.PaddingTop = UDim.new(0, 10)
padding.PaddingLeft = UDim.new(0, 10)
padding.PaddingRight = UDim.new(0, 10)
padding.Parent = frame

local function text(class, caption, height)
    local field = Instance.new(class)
    field.Size = UDim2.new(1, 0, 0, height)
    field.Font = Enum.Font.Gotham
    field.TextSize = 14
    field.TextWrapped = true
    field.TextColor3 = Color3.fromRGB(248, 243, 255)
    field.BackgroundColor3 = Color3.fromRGB(59, 48, 86)
    field.BorderSizePixel = 0
    field.Text = caption
    field.Parent = frame
    return field
end

local heading = text("TextLabel", "Asterelle · Place de test", 25)
heading.BackgroundTransparency = 1
local code = text("TextBox", "", 36)
code.ClearTextOnFocus = false
code.PlaceholderText = "Colle le code de liaison"
local connect = text("TextButton", "Relier cette place", 32)
local status = text("TextLabel", "Copie le code dans ton projet Roblox Asterelle.", 52)
status.BackgroundTransparency = 1
local apply = text("TextButton", "Appliquer une version", 33)
apply.Visible = false
local disconnect = text("TextButton", "Déconnecter", 31)
disconnect.Visible = false

local client = Http:GenerateGUID(false)
local session = nil
local pending = nil
local receipt = nil
local busy = false
local alive = true

local function request(link, route, extra)
    local body = extra or {}
    body.client = client
    body.place = string.format("%.0f", game.PlaceId)
    body.universe = string.format("%.0f", game.GameId)
    body.name = game.Name
    body.audit = true
    body.scenario = true
    body.replay = true
    local success, response = pcall(function()
        return Http:RequestAsync({
            Url = link.url .. "/asterelle/v1/" .. route,
            Method = "POST",
            Headers = { ["Content-Type"] = "application/json", ["X-Asterelle-Link"] = link.secret },
            Body = Http:JSONEncode(body),
        })
    end)
    if not success then return nil, "Liaison indisponible. Autorise l’accès local du plugin et vérifie le code." end
    local decoded, data = pcall(function() return Http:JSONDecode(response.Body) end)
    if not decoded or type(data) ~= "table" then return nil, "Réponse Asterelle illisible." end
    if not response.Success then return nil, data.error or "La liaison a été refusée." end
    return data
end

local function refresh()
    local current = session
    if not current or busy then return end
    busy = true
    local confirmed, reason
    if receipt then
        confirmed, reason = request(current, "result", receipt)
        if confirmed then receipt = nil end
    end
    local payload, errorMessage
    if not reason then payload, errorMessage = request(current, "ping") end
    busy = false
    if session ~= current then return end
    if not payload then
        pending = nil
        status.Text = reason or errorMessage
    else
        pending = payload.pending
        status.Text = pending and ("À lancer · " .. pending.title) or "Place reliée à ton atelier."
    end
    apply.Text = pending and pending.kind == "audit" and "Vérifier cette carte"
        or pending and pending.kind == "scenario" and "Lancer ce scénario" or "Appliquer une version"
    apply.Visible = pending ~= nil and receipt == nil
end

local function installVersion(payload)
    if Run:IsRunning() then error("Arrête le test en cours avant d’appliquer la version.", 0) end
    if not string.match(payload.module, "^[A-Za-z][A-Za-z0-9_]*$") or #payload.module > 48 then
        error("Le nom du module est invalide.", 0)
    end
    local container = Storage:FindFirstChild("Asterelle_Test")
    if container and (not container:IsA("Folder") or container:GetAttribute("AsterelleManaged") ~= true) then
        error("Un dossier portant déjà le nom Asterelle_Test existe. Renomme-le pour réserver cet emplacement.", 0)
    end
    local leaf = payload.module .. "_" .. string.gsub(payload.id, "-", "")
    local existing = container and container:FindFirstChild(leaf)
    if existing then
        if existing:IsA("ModuleScript") and existing:GetAttribute("AsterelleVersion") == payload.id
            and Editor:GetEditorSource(existing) == payload.source then return end
        error("Ce module a déjà été modifié dans Studio. Prépare une nouvelle version.", 0)
    end
    local recording = History:TryBeginRecording("AsterelleVersion", "Appliquer une version Asterelle")
    if not recording then error("Termine l’opération d’édition en cours dans Studio.", 0) end
    local createdFolder = nil
    local module = nil
    local success, reason = pcall(function()
        if not container then
            createdFolder = Instance.new("Folder")
            createdFolder.Name = "Asterelle_Test"
            createdFolder:SetAttribute("AsterelleManaged", true)
            createdFolder.Parent = Storage
            container = createdFolder
        end
        module = Instance.new("ModuleScript")
        module.Name = leaf
        module:SetAttribute("AsterelleVersion", payload.id)
        module:SetAttribute("AsterelleLabel", payload.title)
        module.Parent = container
        Editor:UpdateSourceAsync(module, function() return payload.source end)
    end)
    if success then
        History:FinishRecording(recording, Enum.FinishRecordingOperation.Commit)
    else
        if module then module:Destroy() end
        if createdFolder then createdFolder:Destroy() end
        History:FinishRecording(recording, Enum.FinishRecordingOperation.Cancel)
        error(reason, 0)
    end
end

local function auditMap()
    local world = game:GetService("Workspace")
    local stats = game:GetService("Stats")
    local camera = world.CurrentCamera
    local sampledPosition = camera and camera.CFrame.Position
    local findings = {}
    local categories = {}
    local objects, spawns, moving = 0, 0, 0
    local function coordinates(point)
        if not point then return nil end
        local function round(value) return math.round(value * 10) / 10 end
        return {round(point.X), round(point.Y), round(point.Z)}
    end
    local function mark(kind, instance, message, position)
        if (categories[kind] or 0) >= 3 then return end
        categories[kind] = (categories[kind] or 0) + 1
        local path = instance and instance:GetFullName() or "Vue en cours"
        table.insert(findings, {kind=kind, object=string.sub(path, 1, 120), message=message, position=coordinates(position)})
    end
    local function luminance(color)
        local function linear(value)
            return value <= 0.04045 and value / 12.92 or ((value + 0.055) / 1.055) ^ 2.4
        end
        return linear(color.R) * 0.2126 + linear(color.G) * 0.7152 + linear(color.B) * 0.0722
    end
    local function textChecks(item,position)
        if item:IsA("TextLabel") or item:IsA("TextButton") then
            if not item.Visible or item.Text == "" then return end
            if item.BackgroundTransparency <= 0.05 and item.TextTransparency <= 0.05 then
                local foreground, background = luminance(item.TextColor3), luminance(item.BackgroundColor3)
                local ratio = (math.max(foreground, background) + 0.05) / (math.min(foreground, background) + 0.05)
                if ratio < 4.5 then
                    mark("legibility",item,string.format("Contraste du texte à vérifier (%.1f:1).",ratio),position)
                end
            end
            if not item.TextScaled and item.TextSize < 14 then
                mark("legibility",item,"Texte de moins de 14 px à relire sur un petit écran.",position)
            end
        end
    end
    local scene = world:GetDescendants()
    local partial = #scene > 24000
    for index = 1, math.min(24000, #scene) do
        local item = scene[index]
        if item:IsA("BasePart") then
            objects += 1
            if not item.Anchored then moving += 1 end
            if item:IsA("SpawnLocation") and item.Enabled then
                spawns += 1
                if spawns <= 45 then
                    local filter = RaycastParams.new()
                    filter.FilterType = Enum.RaycastFilterType.Exclude
                    filter.FilterDescendantsInstances = {item}
                    filter.RespectCanCollide = true
                    local ground = world:Raycast(item.Position, Vector3.new(0,-12,0), filter)
                    if not ground and (not item.Anchored or not item.CanCollide) then
                        mark("terrain",item,"Aucun sol solide à moins de 12 studs sous ce départ.",item.Position)
                    end
                    if ground and ground.Material == Enum.Material.Water then
                        mark("terrain",item,"Le terrain sous ce départ est de l’eau.",ground.Position)
                    end
                    local obstacle = world:Raycast(item.Position+Vector3.new(0,item.Size.Y/2+0.1,0),Vector3.new(0,5,0),filter)
                    if obstacle then mark("spawn",item,"Un obstacle occupe l’espace au-dessus du départ.",obstacle.Position) end
                end
            end
            if item.CanCollide and item.Transparency >= 0.95 and item.CanTouch and item.Size.Magnitude >= 12 then
                mark("objects",item,"Grand objet quasi invisible et solide. Vérifie que le blocage est voulu.",item.Position)
            end
        else
            local parent = item:FindFirstAncestorWhichIsA("BasePart")
            textChecks(item,parent and parent.Position)
        end
        if index % 1200 == 0 then task.wait() end
    end
    if spawns == 0 then mark("spawn",nil,"Aucun point de départ actif trouvé dans la carte.",sampledPosition) end
    if spawns > 45 then partial = true end
    if moving > 250 then mark("objects",nil, tostring(moving) .. " pièces non ancrées. Vérifie le coût de la physique.",sampledPosition) end
    local interface = game:GetService("StarterGui"):GetDescendants()
    if #interface > 4000 then partial = true end
    for index = 1, math.min(#interface,4000) do textChecks(interface[index],sampledPosition) end
    local samples = {}
    for index = 1, 12 do
        local seconds = stats.FrameTime
        if seconds > 0 and seconds < 1 then table.insert(samples, seconds*1000) end
        task.wait(0.12)
    end
    table.sort(samples)
    local frameMs = #samples > 4 and samples[math.ceil(#samples * 0.9)] or nil
    if frameMs and frameMs > 25 then
        mark("rendering",nil,string.format("Les images les plus lentes dépassent 25 ms (%.1f ms relevées).", frameMs),sampledPosition)
    end
    return {
        findings=findings, partial=partial, viewport=coordinates(sampledPosition), placeVersion=game.PlaceVersion,
        stats={objects=objects, spawns=spawns, unanchored=moving, frameMs=frameMs, triangles=stats.SceneTriangleCount, calls=stats.SceneDrawcallCount},
    }
end

local function gameplayCommands(replay, find)
    if Run:IsEdit() or not Run:IsRunning() then
        error("Démarre Jouer ou un serveur de test dans Roblox Studio, puis relie cette fenêtre.", 0)
    end
    if replay.platform == "mobile" and not game:GetService("UserInputService").TouchEnabled then
        error("Active l’émulation tactile dans la fenêtre joueur de Roblox Studio avant de relancer.", 0)
    end
    local players = game:GetService("Players"):GetPlayers()
    table.sort(players, function(a, b) return a.UserId < b.UserId end)
    if #players < replay.players then
        error("Ce scénario attend " .. tostring(replay.players) .. " joueurs. Ajoute-les dans le serveur de test de Studio.", 0)
    end
    local function runCommand(command)
        if command.action == "wait" then
            task.wait(command.seconds)
            return {passed=true, detail="Attente effectuée."}
        end
        local target
        if command.action == "walk" then
            local marker = find(command.path)
            if marker and marker:IsA("BasePart") then target = marker.Position end
            if marker and marker:IsA("Model") then target = marker:GetPivot().Position end
            if not target then
                return {passed=false, detail="Le point à rejoindre doit être une pièce ou un modèle dans Workspace."}
            end
        end
        local characters = {}
        local first = command.player == 0 and 1 or command.player
        local last = command.player == 0 and replay.players or command.player
        for index = first, last do
            local actor = players[index].Character
            local humanoid = actor and actor:FindFirstChildOfClass("Humanoid")
            local root = actor and actor:FindFirstChild("HumanoidRootPart")
            if not humanoid or not root or humanoid.Health <= 0 then
                return {passed=false, detail="Un personnage est absent ou doit réapparaître."}
            end
            table.insert(characters, {humanoid=humanoid, root=root, baseY=root.Position.Y, done=false})
        end
        for _, avatar in ipairs(characters) do
            if target then avatar.humanoid:MoveTo(target)
            else avatar.humanoid.Jump = true end
        end
        local passed = 0
        for _ = 1, math.ceil(command.seconds / 0.1) do
            if not Run:IsRunning() then error("Le test Studio s’est arrêté pendant le scénario.", 0) end
            task.wait(0.1)
            for _, avatar in ipairs(characters) do
                if not avatar.done and avatar.root.Parent and avatar.humanoid.Health > 0 then
                    local point = avatar.root.Position
                    local reached = if target then (Vector2.new(point.X, point.Z)-Vector2.new(target.X, target.Z)).Magnitude <= 4
                        and math.abs(point.Y-target.Y) <= 8 else point.Y >= avatar.baseY+0.35
                    if reached then avatar.done = true; passed += 1 end
                end
            end
            if passed == #characters then break end
        end
        if target then
            for _, avatar in ipairs(characters) do
                if not avatar.done and avatar.root.Parent then avatar.humanoid:MoveTo(avatar.root.Position) end
            end
        end
        local noun = target and " arrivée(s)" or " saut(s)"
        return {passed=passed==#characters, detail=tostring(passed) .. "/" .. tostring(#characters) .. noun .. " constaté(s)."}
    end
    local outcomes = {}
    for _, command in ipairs(replay.commands) do table.insert(outcomes, runCommand(command)) end
    return outcomes, #players
end

local function replayScenario(payload)
    local world = game:GetService("Workspace")
    local results, messages = {}, {}
    local function find(path)
        local object = world
        for _, name in ipairs(path) do
            object = object:FindFirstChild(name)
            if not object then return nil end
        end
        return object
    end
    local consoleReady, connection = pcall(function()
        return game:GetService("LogService").MessageOut:Connect(function(message, kind)
            local level = kind == Enum.MessageType.MessageError and "error" or kind == Enum.MessageType.MessageWarning and "warning"
            if not level then return end
            local limit = utf8.offset(message, 241)
            if limit then message = string.sub(message, 1, limit - 1) end
            if #messages >= 12 then table.remove(messages, 1) end
            table.insert(messages, {level=level, text=message})
        end)
    end)
    local editing = Run:IsEdit()
    local commands, playerCount = nil, nil
    local success, reason = pcall(function()
        task.wait(0.25)
        if payload.replay then commands, playerCount = gameplayCommands(payload.replay, find) end
        for _, check in ipairs(payload.checks) do
            local found = find(check.path) ~= nil
            for attempt = 1, 6 do
                if found ~= check.absent or editing then break end
                task.wait(0.25)
                found = find(check.path) ~= nil
            end
            table.insert(results, {found=found})
        end
        if Run:IsEdit() ~= editing then error("Le mode de Studio a changé. Relance le scénario dans la même fenêtre.", 0) end
    end)
    if consoleReady then connection:Disconnect() end
    if not success then error(reason, 0) end
    return {placeVersion=game.PlaceVersion, mode=editing and "edit" or "play", checks=results,
        console=messages, consoleReady=consoleReady, commands=commands, playerCount=playerCount,
        platform=payload.replay and payload.replay.platform or nil}
end

open.Click:Connect(function() widget.Enabled = not widget.Enabled end)
connect.Activated:Connect(function()
    if busy then return end
    local port, secret = string.match(code.Text, "^%s*(%d+)%.([0-9a-f]+)%s*$")
    local number = tonumber(port)
    if not number or number < 1024 or number > 65535 or #secret ~= 64 then
        status.Text = "Le code de liaison est invalide. Recopie celui d’Asterelle."
        return
    end
    if not session or session.secret ~= secret then receipt = nil end
    session = {url = "http://127.0.0.1:" .. tostring(number), secret = secret}
    pending = nil
    code.Text = ""
    disconnect.Visible = true
    refresh()
end)
disconnect.Activated:Connect(function()
    if busy then return end
    session = nil
    pending = nil
    receipt = nil
    apply.Visible = false
    disconnect.Visible = false
    status.Text = "Place déconnectée."
end)
apply.Activated:Connect(function()
    if busy or not session or not pending then return end
    if not pending.kind and Run:IsRunning() then status.Text = "Arrête le test en cours avant d’appliquer la version."; return end
    local current = session
    busy = true
    apply.Visible = false
    local payload, reason = request(current, "take", {id = pending.id})
    if not payload then
        busy = false
        status.Text = reason
        return
    end
    local run = payload.kind == "scenario" and replayScenario or payload.kind == "audit" and auditMap or installVersion
    if payload.kind == "scenario" then status.Text = "Vérifications en cours…" end
    local success, message = pcall(run, payload)
    receipt = {id = payload.id, ok = success, error = not success and tostring(message) or nil, report = success and message or nil}
    pending = nil
    local response = request(current, "result", receipt)
    if response then receipt = nil end
    busy = false
    if session ~= current then return end
    status.Text = success and (payload.kind and "Résultat envoyé à Asterelle." or "Module ajouté dans ServerStorage → Asterelle_Test.") or tostring(message)
end)

plugin.Unloading:Connect(function() alive = false; session = nil end)
task.spawn(function()
    while alive do
        task.wait(3)
        if alive then refresh() end
    end
end)
