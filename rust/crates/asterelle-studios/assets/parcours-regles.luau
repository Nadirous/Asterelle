local Players = game:GetService("Players")
local course = script.Parent
local start = course:WaitForChild("Depart")
local parts = {course:WaitForChild("Balise_1"), course:WaitForChild("Balise_2")}
local finish = course:WaitForChild("Arrivee")
local states = {}

local function track(player)
    if states[player] then return end
    local score = Instance.new("Folder")
    score.Name = "leaderstats"
    score.Parent = player
    local stage = Instance.new("IntValue")
    stage.Name = "Balises"
    stage.Parent = score
    local wins = Instance.new("IntValue")
    wins.Name = "Arrivees"
    wins.Parent = score
    states[player] = {stage = stage, wins = wins, last = start, won = false}
    player.RespawnLocation = start
    local function placeCharacter(character)
        local root = character:WaitForChild("HumanoidRootPart", 5)
        if root and states[player] then
            character:PivotTo(states[player].last.CFrame * CFrame.new(0, 4, 0))
        end
    end
    player.CharacterAdded:Connect(placeCharacter)
    if player.Character then task.spawn(placeCharacter, player.Character) end
end

local function whoTouched(hit)
    local avatar = hit:FindFirstAncestorOfClass("Model")
    return avatar and Players:GetPlayerFromCharacter(avatar)
end

for index, checkpoint in ipairs(parts) do
    checkpoint.Touched:Connect(function(hit)
        local player = whoTouched(hit)
        local state = player and states[player]
        if state and state.stage.Value == index - 1 then
            state.stage.Value = index
            state.last = checkpoint
        end
    end)
end

finish.Touched:Connect(function(hit)
    local player = whoTouched(hit)
    local state = player and states[player]
    if state and state.stage.Value == #parts and not state.won then
        state.won = true
        state.wins.Value += 1
    end
end)

Players.PlayerAdded:Connect(track)
Players.PlayerRemoving:Connect(function(player) states[player] = nil end)
for _, player in Players:GetPlayers() do task.spawn(track, player) end
