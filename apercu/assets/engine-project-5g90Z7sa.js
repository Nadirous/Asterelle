import{S as e,j as t}from"./index-CgP1qB4T.js";import{exportEngineScene as n}from"./game-scene-view-DfiGZ7U0.js";var r=`using System;
using System.Collections.Generic;
using UnityEngine;

namespace Asterelle
{
    public sealed class AsterelleLevel : MonoBehaviour
    {
        [Serializable] public class Project { public string title; public Level[] levels; public View scene; }
        [Serializable] public class Level
        {
            public string id, title;
            public int width, height, spawn, timer;
            public string[] ground, decor, walls, objects;
            public Link[] exits;
            public Gate[] switches;
            public Points score;
        }
        [Serializable] public class Link { public string levelId; public int cell, entry; }
        [Serializable] public class Gate { public int cell; public int[] gates; public string mode; }
        [Serializable] public class Points { public int crystal, checkpoint, exit; }
        [Serializable] public class View
        {
            public float[] point;
            public string sky, color;
            public float angle, azimuth, height, power;
        }

        public TextAsset source;
        public Camera cameraView;
        private Project project;
        private Level level;
        private Transform map, avatar;
        private int current, cell, checkpoint, score;
        private string message;
        private bool won;
        private float started, nextMove;
        private readonly Dictionary<int, GameObject> doors = new();
        private readonly Dictionary<int, GameObject> items = new();
        private readonly HashSet<int> visited = new();
        private readonly Dictionary<string, Material> colors = new();

        private void Start()
        {
            project = JsonUtility.FromJson<Project>(source.text);
            if (project?.levels?.Length > 0) Open(0, -1);
        }

        private static string Shade(string tile) => tile switch
        {
            "grass" => "#718466", "moss" => "#7d925b", "clay" => "#ab7862", "slate" => "#8585a4",
            "water" => "#477d95", "pine" => "#537a48", "stone" => "#a4a8ba", "fence" => "#b67c56",
            "flowers" => "#edb1ae", "exit" => "#ffc28b", "crystal" => "#a0e9fb", "checkpoint" => "#bd8be9",
            "switch" => "#ffe19b", "gate" => "#c87da8", "hurdle" => "#b9896d", "item" => "#faafd2", "avatar" => "#fef5ff", _ => "#504e71"
        };

        private GameObject Piece(string name, string style, int index, float height, float footprint, PrimitiveType type = PrimitiveType.Cube)
        {
            style ??= "";
            var piece = GameObject.CreatePrimitive(type);
            piece.name = name + " " + index;
            piece.transform.SetParent(map, false);
            piece.transform.localPosition = Position(index, height / 2f - .04f);
            piece.transform.localScale = new Vector3(footprint, height, footprint);
            if (!colors.TryGetValue(style, out var material))
            {
                var shader = Shader.Find("Standard") ?? Shader.Find("Unlit/Color");
                material = new Material(shader);
                ColorUtility.TryParseHtmlString(Shade(style), out var color);
                material.color = color;
                colors.Add(style, material);
            }
            piece.GetComponent<Renderer>().sharedMaterial = material;
            return piece;
        }

        private Vector3 Position(int index, float vertical) => new(index % level.width, vertical, -(index / level.width));

        private void Open(int index, int entry)
        {
            if (map) Destroy(map.gameObject);
            doors.Clear(); items.Clear(); visited.Clear();
            current = index; level = project.levels[index]; won = false;
            cell = entry >= 0 && entry < level.width * level.height ? entry : level.spawn;
            checkpoint = cell; started = Time.time; nextMove = 0;
            message = "Rejoins la sortie";
            map = new GameObject(level.title).transform;
            for (var i = 0; i < level.width * level.height; i++)
            {
                Piece("Sol", level.ground[i], i, .08f, .99f).transform.localPosition = Position(i, -.08f);
                if (!string.IsNullOrEmpty(level.decor[i])) Piece("Décor", level.decor[i], i, .35f, .45f);
                if (!string.IsNullOrEmpty(level.walls[i]))
                {
                    var wall = Piece("Obstacle", level.walls[i], i, .58f, .95f);
                    if (level.walls[i] == "gate") doors.Add(i, wall);
                }
                switch (level.objects[i])
                {
                    case "crystal": items.Add(i, Piece("Cristal", "crystal", i, .48f, .32f, PrimitiveType.Sphere)); break;
                    case "item": items.Add(i, Piece("Objet", "item", i, .34f, .32f)); break;
                    case "switch": Piece("Interrupteur", "switch", i, .14f, .45f); break;
                    case "checkpoint": Piece("Repère", "checkpoint", i, .17f, .64f); break;
                    case "exit": Piece("Sortie", "exit", i, .18f, .80f); break;
                }
            }
            avatar = Piece("Joueur", "avatar", cell, .65f, .50f, PrimitiveType.Capsule).transform;
            cameraView.orthographic = true;
            cameraView.orthographicSize = Mathf.Max(level.height, level.width / Mathf.Max(.65f, cameraView.aspect)) / 2f + 1f;
            cameraView.transform.SetPositionAndRotation(new Vector3((level.width-1)*.5f, 60f, -(level.height-1)*.5f), Quaternion.Euler(90f, 0f, 0f));
        }

        private bool At(KeyCode key) => Input.GetKey(key);
        private void Update()
        {
            if (level == null) return;
            if (Input.GetKeyDown(KeyCode.R)) { score = 0; Open(current, -1); return; }
            if (Input.GetKeyDown(KeyCode.Backspace)) { cell = checkpoint; avatar.position = Position(cell, .33f); }
            if (won || level.timer > 0 && Time.time - started >= level.timer) return;
            if (Input.GetKeyDown(KeyCode.E))
            {
                foreach (var gate in level.switches)
                    if (gate.cell == cell)
                        foreach (var index in gate.gates)
                            if (doors.TryGetValue(index, out var door)) door.SetActive(gate.mode == "toggle" && !door.activeSelf);
            }
            if (Time.time < nextMove) return;
            if (At(KeyCode.UpArrow) || At(KeyCode.Z) || At(KeyCode.W)) Move(0, -1);
            else if (At(KeyCode.DownArrow) || At(KeyCode.S)) Move(0, 1);
            else if (At(KeyCode.LeftArrow) || At(KeyCode.Q) || At(KeyCode.A)) Move(-1, 0);
            else if (At(KeyCode.RightArrow) || At(KeyCode.D)) Move(1, 0);
        }

        private void Move(int dx, int dy)
        {
            nextMove = Time.time + .14f;
            var x = cell % level.width + dx;
            var y = cell / level.width + dy;
            if (x < 0 || y < 0 || x >= level.width || y >= level.height) return;
            var next = y * level.width + x;
            var wall = level.walls[next];
            if ((!string.IsNullOrEmpty(wall) && (wall != "gate" || doors[next].activeSelf)) || level.ground[next] == "water" ||
                level.decor[next] == "pine" || level.decor[next] == "stone" || level.decor[next] == "fence") return;
            cell = next; avatar.position = Position(cell, .33f);
            if (items.Remove(cell, out var item))
            {
                Destroy(item);
                if (level.objects[cell] == "crystal") score += level.score.crystal;
            }
            if (level.objects[cell] == "checkpoint")
            {
                checkpoint = cell;
                if (visited.Add(cell)) score += level.score.checkpoint;
            }
            if (level.objects[cell] != "exit") return;
            score += level.score.exit;
            foreach (var link in level.exits)
                if (link.cell == cell)
                {
                    var destination = Array.FindIndex(project.levels, row => row.id == link.levelId);
                    if (destination >= 0) { Open(destination, link.entry); return; }
                }
            won = true; message = "Sortie atteinte";
        }

        private void OnGUI()
        {
            if (level == null) return;
            var remains = level.timer > 0 ? Mathf.Max(0, Mathf.CeilToInt(level.timer - (Time.time - started))) : -1;
            var status = remains == 0 ? "Temps écoulé" : message;
            GUI.Box(new Rect(12, 12, 390, 85), level.title + "  ·  " + score + " pts" + (remains >= 0 ? "  ·  " + remains + " s" : "") +
                    "\\n" + status + "\\nFlèches · E Interagir · R Recommencer");
        }
    }
}
`,i=`using UnityEngine;

namespace Asterelle
{
    [RequireComponent(typeof(CharacterController))]
    public sealed class AsterelleWalk : MonoBehaviour
    {
        public Camera eyes;
        private CharacterController controller;
        private float pitch, vertical;
        private void Awake() { controller = GetComponent<CharacterController>(); }
        private void Update()
        {
            if (Input.GetMouseButtonDown(0)) Cursor.lockState = CursorLockMode.Locked;
            if (Input.GetKeyDown(KeyCode.Escape)) Cursor.lockState = CursorLockMode.None;
            if (Cursor.lockState == CursorLockMode.Locked)
            {
                transform.Rotate(0, Input.GetAxis("Mouse X") * 2f, 0);
                pitch = Mathf.Clamp(pitch - Input.GetAxis("Mouse Y") * 2f, -80f, 80f);
                eyes.transform.localRotation = Quaternion.Euler(pitch, 0, 0);
            }
            var x = HorizontalAxis(KeyCode.D, KeyCode.RightArrow, KeyCode.A, KeyCode.Q, KeyCode.LeftArrow);
            var z = Axis(KeyCode.W, KeyCode.Z, KeyCode.UpArrow, KeyCode.S, KeyCode.DownArrow);
            var movement = Vector3.ClampMagnitude(transform.right * x + transform.forward * z, 1f);
            if (controller.isGrounded) vertical = Input.GetKeyDown(KeyCode.Space) ? 5f : -2f;
            else vertical += Physics.gravity.y * Time.deltaTime;
            controller.Move((movement * 4.5f + Vector3.up * vertical) * Time.deltaTime);
        }
        private static float Axis(KeyCode p1, KeyCode p2, KeyCode p3, KeyCode n1, KeyCode n2) =>
            (Input.GetKey(p1) || Input.GetKey(p2) || Input.GetKey(p3) ? 1f : 0f) - (Input.GetKey(n1) || Input.GetKey(n2) ? 1f : 0f);
        private static float HorizontalAxis(KeyCode p1, KeyCode p2, KeyCode n1, KeyCode n2, KeyCode n3) =>
            (Input.GetKey(p1) || Input.GetKey(p2) ? 1f : 0f) - (Input.GetKey(n1) || Input.GetKey(n2) || Input.GetKey(n3) ? 1f : 0f);
    }
}
`,a=`using System.IO;
using UnityEditor;
using UnityEditor.SceneManagement;
using UnityEngine;
using UnityEngine.Rendering;
using UnityEngine.SceneManagement;

namespace Asterelle
{
    [InitializeOnLoad]
    public static class AsterelleImport
    {
        private const string DataPath = "Assets/Asterelle/Projet.json";
        private const string GlbPath = "Assets/Asterelle/Decor.glb";
        private const string ScenePath = "Assets/Asterelle/Jeu.unity";
        static AsterelleImport() { EditorApplication.delayCall += OpenOnImport; }
        private static void OpenOnImport()
        {
            if (EditorApplication.isPlayingOrWillChangePlaymode || File.Exists(ScenePath) || !File.Exists(DataPath)) return;
            Import();
        }
        [MenuItem("Asterelle/Préparer la scène")]
        public static void Import()
        {
            if (File.Exists(ScenePath)) { EditorSceneManager.OpenScene(ScenePath); return; }
            var source = AssetDatabase.LoadAssetAtPath<TextAsset>(DataPath);
            if (!source) return;
            var data = JsonUtility.FromJson<AsterelleLevel.Project>(source.text);
            var decorated = File.Exists(GlbPath);
            var model = decorated ? AssetDatabase.LoadAssetAtPath<GameObject>(GlbPath) : null;
            if (decorated && !model)
            {
                Debug.LogWarning("Asterelle : attends l’installation de glTFast puis choisis Asterelle > Préparer la scène.");
                return;
            }
            Scene scene = EditorSceneManager.NewScene(NewSceneSetup.EmptyScene, NewSceneMode.Single);
            var cameraObject = new GameObject("Caméra", typeof(Camera), typeof(AudioListener));
            cameraObject.tag = "MainCamera";
            var camera = cameraObject.GetComponent<Camera>();
            camera.clearFlags = CameraClearFlags.SolidColor;
            camera.backgroundColor = ReadColor(data.scene?.sky, new Color(.15f,.17f,.25f));
            RenderSettings.ambientMode = AmbientMode.Flat;
            RenderSettings.ambientLight = new Color(.53f,.52f,.59f);
            var sun = new GameObject("Lumière", typeof(Light)).GetComponent<Light>();
            sun.type = LightType.Directional;
            sun.color = ReadColor(data.scene?.color, Color.white);
            sun.intensity = data.scene != null ? Mathf.Max(.4f, data.scene.power / 1.5f) : 1.1f;
            sun.transform.rotation = Quaternion.Euler(data.scene?.height ?? 50f, -(data.scene?.azimuth ?? 40f), 0);
            if (model)
            {
                var world = (GameObject)Object.Instantiate(model);
                world.name = "Décor Asterelle";
                foreach (var mesh in world.GetComponentsInChildren<MeshFilter>())
                {
                    if (!mesh.sharedMesh || mesh.GetComponent<Collider>()) continue;
                    var collider = mesh.gameObject.AddComponent<MeshCollider>();
                    collider.sharedMesh = mesh.sharedMesh;
                }
                var start = data.scene.point;
                var player = new GameObject("Joueur", typeof(CharacterController), typeof(AsterelleWalk));
                player.transform.position = new Vector3(start[0], start[1] - 1.65f, -start[2]);
                player.transform.rotation = Quaternion.Euler(0, -data.scene.angle, 0);
                var body = player.GetComponent<CharacterController>();
                body.height = 1.8f; body.radius = .32f; body.center = new Vector3(0, .9f, 0);
                camera.transform.SetParent(player.transform, false);
                camera.transform.localPosition = new Vector3(0, 1.65f, 0);
                player.GetComponent<AsterelleWalk>().eyes = camera;
            }
            else
            {
                var game = new GameObject("Niveaux Asterelle", typeof(AsterelleLevel)).GetComponent<AsterelleLevel>();
                game.source = source; game.cameraView = camera;
            }
            EditorSceneManager.SaveScene(scene, ScenePath);
            EditorBuildSettings.scenes = new[] { new EditorBuildSettingsScene(ScenePath, true) };
        }
        private static Color ReadColor(string text, Color fallback) => ColorUtility.TryParseHtmlString(text, out var value) ? value : fallback;
    }
}
`,o=`using UnrealBuildTool;

public class AsterelleGame : ModuleRules
{
    public AsterelleGame(ReadOnlyTargetRules target) : base(target)
    {
        PCHUsage = PCHUsageMode.UseExplicitOrSharedPCHs;
        PublicDependencyModuleNames.AddRange(new[] { "Core", "CoreUObject", "Engine", "InputCore", "Json" });
    }
}
`,s=`using UnrealBuildTool;

public class AsterelleGameTarget : TargetRules
{
    public AsterelleGameTarget(TargetInfo target) : base(target)
    {
        Type = TargetType.Game;
        DefaultBuildSettings = BuildSettingsVersion.Latest;
        IncludeOrderVersion = EngineIncludeOrderVersion.Latest;
        ExtraModuleNames.Add("AsterelleGame");
    }
}
`,c=`using UnrealBuildTool;

public class AsterelleGameEditorTarget : TargetRules
{
    public AsterelleGameEditorTarget(TargetInfo target) : base(target)
    {
        Type = TargetType.Editor;
        DefaultBuildSettings = BuildSettingsVersion.Latest;
        IncludeOrderVersion = EngineIncludeOrderVersion.Latest;
        ExtraModuleNames.Add("AsterelleGame");
    }
}
`,l=`#pragma once

#include "CoreMinimal.h"
#include "GameFramework/GameModeBase.h"
#include "AsterelleGameMode.generated.h"

class FJsonObject;
class AStaticMeshActor;
class ACameraActor;
class UMaterialInterface;

UCLASS()
class ASTERELLEGAME_API AAsterelleGameMode : public AGameModeBase
{
    GENERATED_BODY()
public:
    AAsterelleGameMode();
    virtual void BeginPlay() override;
    virtual void Tick(float DeltaSeconds) override;

private:
    AStaticMeshActor* Piece(int32 Index, const FString& Kind, float Height, float Size, float Elevation = 0.f);
    FVector Position(int32 Index, float Elevation) const;
    void LoadLevel(int32 Index, int32 Entry = INDEX_NONE);
    void Move(int32 DX, int32 DY);
    FString Tile(const FString& Layer, int32 Index) const;
    int32 Points(const FString& Key) const;
    void Interact();
    void Status(const FString& Message) const;

    TArray<TSharedPtr<FJsonObject>> Levels;
    TSharedPtr<FJsonObject> Level;
    TArray<TWeakObjectPtr<AStaticMeshActor>> Pieces;
    TMap<int32, TWeakObjectPtr<AStaticMeshActor>> Doors, Items;
    TSet<int32> OpenDoors, Checkpoints;
    TMap<FString, TWeakObjectPtr<UMaterialInterface>> Materials;
    TWeakObjectPtr<AStaticMeshActor> Player;
    TWeakObjectPtr<ACameraActor> Camera;
    int32 Current = 0, Width = 0, Height = 0, Cell = 0, Checkpoint = 0, Score = 0;
    float NextMove = 0, Started = 0;
    bool Finished = false;
};
`,u=`#include "AsterelleGameMode.h"
#include "Camera/CameraActor.h"
#include "Camera/CameraComponent.h"
#include "Components/StaticMeshComponent.h"
#include "Dom/JsonObject.h"
#include "Engine/Engine.h"
#include "Engine/StaticMeshActor.h"
#include "Engine/World.h"
#include "GameFramework/DefaultPawn.h"
#include "GameFramework/PlayerController.h"
#include "HAL/Platform.h"
#include "InputCoreTypes.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "Modules/ModuleManager.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"

IMPLEMENT_PRIMARY_GAME_MODULE(FDefaultGameModuleImpl, AsterelleGame, "AsterelleGame");

namespace
{
    const TArray<TSharedPtr<FJsonValue>> Empty;
    const TArray<TSharedPtr<FJsonValue>>& Entries(const TSharedPtr<FJsonObject>& Object, const FString& Key)
    {
        const TArray<TSharedPtr<FJsonValue>>* Values = nullptr;
        return Object && Object->TryGetArrayField(Key, Values) && Values ? *Values : Empty;
    }
    FString Value(const TSharedPtr<FJsonObject>& Object, const FString& Name)
    {
        FString Result;
        if (Object) Object->TryGetStringField(Name, Result);
        return Result;
    }
    FColor Shade(const FString& Name)
    {
        static const TMap<FString, FString> Shades = {
            {TEXT("grass"), TEXT("718466")}, {TEXT("moss"), TEXT("7d925b")}, {TEXT("clay"), TEXT("ab7862")},
            {TEXT("water"), TEXT("477d95")}, {TEXT("pine"), TEXT("537a48")}, {TEXT("slate"), TEXT("8585a4")},
            {TEXT("checkpoint"), TEXT("bd8be9")}, {TEXT("exit"), TEXT("ffc28b")}, {TEXT("gate"), TEXT("c87da8")},
            {TEXT("crystal"), TEXT("a0e9fb")}, {TEXT("player"), TEXT("ffffff")}, {TEXT("switch"), TEXT("ffe19b")},
            {TEXT("item"), TEXT("faafd2")}, {TEXT("flowers"), TEXT("edb1ae")}
        };
        const FString* Hex = Shades.Find(Name);
        return FColor::FromHex(Hex ? *Hex : TEXT("666386"));
    }
}

AAsterelleGameMode::AAsterelleGameMode()
{
    DefaultPawnClass = ADefaultPawn::StaticClass();
    PrimaryActorTick.bCanEverTick = true;
}

void AAsterelleGameMode::BeginPlay()
{
    Super::BeginPlay();
    SetActorTickEnabled(false);
    FString Text;
    const FString Path = FPaths::Combine(FPaths::ProjectContentDir(), TEXT("AsterelleData"), TEXT("Projet.json"));
    if (!FFileHelper::LoadFileToString(Text, *Path)) return;
    TSharedPtr<FJsonObject> Project;
    const auto Reader = TJsonReaderFactory<>::Create(Text);
    if (!FJsonSerializer::Deserialize(Reader, Project) || !Project) return;
    for (const auto& Entry : Entries(Project, TEXT("levels")))
        if (Entry->Type == EJson::Object) Levels.Add(Entry->AsObject());
    if (Levels.IsEmpty()) return;
    LoadLevel(0);
    SetActorTickEnabled(Width > 0);
}

AStaticMeshActor* AAsterelleGameMode::Piece(int32 Index, const FString& Kind, float Tall, float Size, float Elevation)
{
    auto* Actor = GetWorld()->SpawnActor<AStaticMeshActor>(Position(Index, Elevation + Tall * 50.f), FRotator::ZeroRotator);
    if (!Actor) return nullptr;
    auto* Mesh = Actor->GetStaticMeshComponent();
    Mesh->SetMobility(EComponentMobility::Movable);
    Mesh->SetCollisionEnabled(ECollisionEnabled::NoCollision);
    static auto* Cube = LoadObject<UStaticMesh>(nullptr, TEXT("/Engine/BasicShapes/Cube.Cube"));
    Mesh->SetStaticMesh(Cube);
    Actor->SetActorScale3D(FVector(Size, Size, Tall));
    auto& Style = Materials.FindOrAdd(Kind);
    if (!Style.IsValid())
    {
        auto* Base = LoadObject<UMaterialInterface>(nullptr, TEXT("/Engine/BasicShapes/BasicShapeMaterial.BasicShapeMaterial"));
        if (Base)
        {
            auto* Tint = UMaterialInstanceDynamic::Create(Base, this);
            Tint->SetVectorParameterValue(TEXT("Color"), FLinearColor(Shade(Kind)));
            Style = Tint;
        }
    }
    if (Style.IsValid()) Mesh->SetMaterial(0, Style.Get());
    Pieces.Add(Actor);
    return Actor;
}

FVector AAsterelleGameMode::Position(int32 Index, float Elevation) const
{
    return FVector((Index % Width) * 100.f, (Index / Width) * 100.f, Elevation);
}

FString AAsterelleGameMode::Tile(const FString& Layer, int32 Index) const
{
    const auto& Data = Entries(Level, Layer);
    return Data.IsValidIndex(Index) && Data[Index]->Type == EJson::String ? Data[Index]->AsString() : FString();
}

int32 AAsterelleGameMode::Points(const FString& Key) const
{
    const TSharedPtr<FJsonObject>* Scores = nullptr;
    int32 Result = 0;
    if (Level->TryGetObjectField(TEXT("score"), Scores) && Scores && *Scores) (*Scores)->TryGetNumberField(Key, Result);
    return Result;
}

void AAsterelleGameMode::LoadLevel(int32 Index, int32 Entry)
{
    if (!Levels.IsValidIndex(Index)) return;
    for (auto& Actor : Pieces) if (Actor.IsValid()) Actor->Destroy();
    Pieces.Reset(); Doors.Reset(); OpenDoors.Reset(); Checkpoints.Reset(); Items.Reset();
    Current = Index; Level = Levels[Index];
    Width = Level->GetIntegerField(TEXT("width"));
    Height = Level->GetIntegerField(TEXT("height"));
    if (Width < 1 || Height < 1 || Width > 40 || Height > 40) return;
    Cell = FMath::Clamp(Entry == INDEX_NONE ? Level->GetIntegerField(TEXT("spawn")) : Entry, 0, Width * Height - 1);
    Checkpoint = Cell; Finished = false; Started = GetWorld()->GetTimeSeconds();
    for (int32 I = 0; I < Width * Height; ++I)
    {
        Piece(I, Tile(TEXT("ground"), I), .08f, .99f, -8.f);
        const FString Decoration = Tile(TEXT("decor"), I);
        if (!Decoration.IsEmpty()) Piece(I, Decoration, .3f, .52f);
        const FString Wall = Tile(TEXT("walls"), I);
        if (!Wall.IsEmpty())
        {
            auto* Obstacle = Piece(I, Wall, .55f, .95f);
            if (Wall == TEXT("gate")) Doors.Add(I, Obstacle);
        }
        const FString Object = Tile(TEXT("objects"), I);
        if (Object == TEXT("exit") || Object == TEXT("checkpoint") || Object == TEXT("switch")) Piece(I, Object, .12f, .65f);
        else if (Object == TEXT("crystal") || Object == TEXT("item")) Items.Add(I, Piece(I, Object, .36f, .31f));
    }
    Player = Piece(Cell, TEXT("player"), .7f, .46f);
    if (!Camera.IsValid()) Camera = GetWorld()->SpawnActor<ACameraActor>();
    if (Camera.IsValid())
    {
        Camera->SetActorLocationAndRotation(FVector((Width-1)*50.f, (Height-1)*50.f, 2500.f), FRotator(-90.f, -90.f, 0.f));
        auto* Lens = Camera->GetCameraComponent();
        Lens->ProjectionMode = ECameraProjectionMode::Orthographic;
        Lens->OrthoWidth = FMath::Max(Height * 170.f, Width * 170.f) + 110.f;
        if (auto* Control = GetWorld()->GetFirstPlayerController())
        {
            Control->bAutoManageActiveCameraTarget = false;
            Control->SetViewTarget(Camera.Get());
        }
    }
    Status(Value(Level, TEXT("title")) + TEXT(" — Flèches : déplacement, E : interagir, R : recommencer"));
}

void AAsterelleGameMode::Tick(float DeltaSeconds)
{
    Super::Tick(DeltaSeconds);
    if (!Level || !Player.IsValid()) return;
    auto* Control = GetWorld()->GetFirstPlayerController();
    if (!Control) return;
    if (Control->WasInputKeyJustPressed(EKeys::R)) { Score = 0; LoadLevel(Current); return; }
    if (Control->WasInputKeyJustPressed(EKeys::BackSpace)) { Cell = Checkpoint; Player->SetActorLocation(Position(Cell, 35.f)); }
    const float Now = GetWorld()->GetTimeSeconds();
    const int32 Timer = Level->GetIntegerField(TEXT("timer"));
    if (Finished) return;
    if (Timer > 0 && Now-Started >= Timer) { Finished = true; Status(TEXT("Temps écoulé")); return; }
    if (Control->WasInputKeyJustPressed(EKeys::E)) Interact();
    if (Now < NextMove) return;
    if (Control->IsInputKeyDown(EKeys::Up)) Move(0,-1);
    else if (Control->IsInputKeyDown(EKeys::Down)) Move(0,1);
    else if (Control->IsInputKeyDown(EKeys::Left)) Move(-1,0);
    else if (Control->IsInputKeyDown(EKeys::Right)) Move(1,0);
}

void AAsterelleGameMode::Interact()
{
    for (const auto& Entry : Entries(Level, TEXT("switches")))
    {
        const auto Rule = Entry->AsObject();
        if (Rule->GetIntegerField(TEXT("cell")) != Cell) continue;
        for (const auto& Door : Entries(Rule, TEXT("gates")))
        {
            const int32 Index = int32(Door->AsNumber());
            const bool Open = Value(Rule, TEXT("mode")) != TEXT("toggle") || !OpenDoors.Contains(Index);
            if (Open) OpenDoors.Add(Index); else OpenDoors.Remove(Index);
            if (auto* SceneDoor = Doors.Find(Index); SceneDoor && SceneDoor->IsValid()) SceneDoor->Get()->SetActorHiddenInGame(Open);
        }
    }
}

void AAsterelleGameMode::Move(int32 DX, int32 DY)
{
    NextMove = GetWorld()->GetTimeSeconds() + .14f;
    const int32 X = Cell % Width + DX, Y = Cell / Width + DY;
    if (X < 0 || Y < 0 || X >= Width || Y >= Height) return;
    const int32 Next = Y * Width + X;
    const FString Wall = Tile(TEXT("walls"), Next), Decor = Tile(TEXT("decor"), Next);
    if ((!Wall.IsEmpty() && (Wall != TEXT("gate") || !OpenDoors.Contains(Next))) || Tile(TEXT("ground"), Next) == TEXT("water") ||
        Decor == TEXT("pine") || Decor == TEXT("stone") || Decor == TEXT("fence")) return;
    Cell = Next;
    Player->SetActorLocation(Position(Cell, 35.f));
    const FString TileObject = Tile(TEXT("objects"), Cell);
    TWeakObjectPtr<AStaticMeshActor> Item;
    if (Items.RemoveAndCopyValue(Cell, Item))
    {
        if (Item.IsValid()) Item->Destroy();
        if (TileObject == TEXT("crystal")) { Score += Points(TEXT("crystal")); Status(TEXT("Cristal ramassé")); }
    }
    if (TileObject == TEXT("checkpoint"))
    {
        Checkpoint = Cell;
        if (!Checkpoints.Contains(Cell)) { Score += Points(TEXT("checkpoint")); Checkpoints.Add(Cell); }
        Status(TEXT("Repère enregistré"));
    }
    if (TileObject != TEXT("exit")) return;
    Score += Points(TEXT("exit"));
    for (const auto& Exit : Entries(Level, TEXT("exits")))
    {
        const auto Link = Exit->AsObject();
        if (Link->GetIntegerField(TEXT("cell")) != Cell) continue;
        const FString Destination = Value(Link, TEXT("levelId"));
        const auto Found = Levels.IndexOfByPredicate([&](const auto& Candidate) { return Value(Candidate, TEXT("id")) == Destination; });
        if (Found != INDEX_NONE) { LoadLevel(Found, Link->GetIntegerField(TEXT("entry"))); return; }
    }
    Finished = true;
    Status(TEXT("Sortie atteinte"));
}

void AAsterelleGameMode::Status(const FString& Message) const
{
    if (GEngine) GEngine->AddOnScreenDebugMessage(1031, 5.f, FColor::White,
        FString::Printf(TEXT("%s  ·  %d pts"), *Message, Score));
}
`,d=`import json
from pathlib import Path

import unreal

MAP = '/Game/Asterelle/Jeu'
FOLDER = '/Game/Asterelle/Decor'


def number_color(hex_color):
    value = hex_color.removeprefix('#')
    return unreal.LinearColor(r=int(value[0:2], 16) / 255, g=int(value[2:4], 16) / 255,
                              b=int(value[4:6], 16) / 255, a=1)


def import_scene():
    if unreal.EditorAssetLibrary.does_asset_exist(MAP):
        return
    data_path = Path(unreal.Paths.project_content_dir()) / 'AsterelleData'
    data = json.loads((data_path / 'Projet.json').read_text(encoding='utf-8'))
    design = data.get('scene')
    level_editor = unreal.get_editor_subsystem(unreal.LevelEditorSubsystem)
    editor = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)
    tools = unreal.AssetToolsHelpers.get_asset_tools()
    model = data_path / 'Decor.glb'
    meshes = []
    if design and model.is_file():
        task = unreal.AssetImportTask()
        for name, value in {
            'filename': str(model.resolve()), 'destination_path': FOLDER, 'automated': True,
            'replace_existing': False, 'save': True,
        }.items():
            task.set_editor_property(name, value)
        tools.import_asset_tasks([task])
        meshes = [asset for asset in task.get_objects() if isinstance(asset, unreal.StaticMesh)]
        if not meshes:
            raise RuntimeError('Le décor GLB n’a pas été importé. Vérifie le plugin Interchange et relance l’éditeur.')
    unreal.EditorAssetLibrary.make_directory('/Game/Asterelle')
    if not level_editor.new_level(MAP, False):
        raise RuntimeError('Le niveau Asterelle n’a pas été créé.')
    zero = unreal.Vector()
    for mesh in meshes:
        body = mesh.get_editor_property('body_setup')
        if body:
            body.set_editor_property('collision_trace_flag', unreal.CollisionTraceFlag.CTF_USE_COMPLEX_AS_SIMPLE)
            editor_asset = unreal.EditorAssetLibrary.get_path_name_for_loaded_asset(mesh)
            unreal.EditorAssetLibrary.save_asset(editor_asset)
        actor = editor.spawn_actor_from_class(unreal.StaticMeshActor, zero)
        mesh_component = actor.get_editor_property('static_mesh_component')
        mesh_component.set_static_mesh(mesh)
        actor.set_actor_label(mesh.get_name())
    position = unreal.Vector(0, 0, 300)
    direction = unreal.Rotator()
    if design:
        x, y, z = design['point']
        position = unreal.Vector(-100 * z, 100 * x, 100 * y)
        direction = unreal.Rotator(yaw=-design['angle'])
    editor.spawn_actor_from_class(unreal.PlayerStart, position, direction)
    sun = editor.spawn_actor_from_class(unreal.DirectionalLight, unreal.Vector(0, 0, 450),
                                        unreal.Rotator(pitch=-(design or {}).get('height', 50), yaw=(design or {}).get('azimuth', 40)))
    light = sun.get_component_by_class(unreal.DirectionalLightComponent)
    light.set_intensity(3.0 * (design or {}).get('power', 2.0))
    light.set_light_color(number_color((design or {}).get('color', '#fff2df')))
    if design:
        editor.spawn_actor_from_class(unreal.SkyLight, zero)
    else:
        floor = editor.spawn_actor_from_class(unreal.SkyLight, zero)
        floor.set_actor_label('Lumière ambiante')
    level_editor.save_current_level()
    unreal.log('Asterelle : carte Jeu enregistrée dans /Game/Asterelle.')


def run():
    try:
        import_scene()
    except Exception as error:
        unreal.log_error(f'Asterelle : {error}')


run()
`,f=new TextEncoder,p=e=>typeof e==`string`?f.encode(e):e,m=e=>JSON.stringify(e,null,2)+`
`,h={unity:`Unity`,unreal:`Unreal Engine`},g={level:`Niveaux 2D`,scene:`Scène 3D`},_={unity:`Unity 6 LTS`,unreal:`Unreal Engine 5.6`},v=(e,t)=>e.normalize(`NFKD`).replace(/\p{M}/gu,``).replace(/[^a-zA-Z0-9]+/g,`-`).replace(/^-+|-+$/g,``).slice(0,68)+`-`+(t===`unity`?`Unity`:`Unreal`);function y(e,t,n){let r=n?.lights.find(e=>e.id===n.light);return{title:e,scene:n?{...n.player,...r}:null,levels:t.map(({title:e,level:t})=>{let n=t.layers.objects.indexOf(`spawn`);return{title:e,id:t.id,width:t.width,height:t.height,spawn:Math.max(0,n),...t.layers,timer:t.timer,score:t.score,exits:Object.entries(t.links).map(([e,t])=>({cell:Number(e),...t})),switches:t.logic?.switches||[]}})}}function b(e,t,n){let r=t===`unity`?[`1. Installe Unity 6 LTS dans Unity Hub.`,`2. Dans Unity Hub, clique sur Ajouter puis Ajouter un projet depuis le disque. Choisis le dossier contenant Assets et ProjectSettings.`,`3. Attends l’import puis ouvre Assets/Asterelle/Jeu.unity. Si la scène est encore absente, utilise le menu Asterelle, puis Préparer la scène.`,`4. Clique sur Play. Pour créer un jeu autonome, choisis File puis Build Profiles.`]:[`1. Installe Unreal Engine 5.6 et les outils de compilation C++ pour Unreal Engine.`,`2. Ouvre AsterelleGame.uproject, puis clique sur Oui pour compiler le module si Unreal le demande.`,`3. Attends l’import. La carte Jeu apparaît dans Content/Asterelle et s’ouvre automatiquement au premier import.`,`4. Clique sur Play. Pour une version autonome, utilise Platforms puis Package Project.`],i=n.scene?[`Scène 3D : entre dans le jeu pour parcourir le décor à la souris et au clavier.`]:[`Niveaux 2D : utilise les flèches, E pour agir sur un interrupteur, Retour arrière pour retrouver un repère et R pour recommencer.`,`Les règles avancées, les sprites personnalisés, les plateformes et les effets d’Asterelle restent dans le fichier Source Asterelle.json, à adapter dans le moteur.`];return[e,`Projet pour `+h[t],``,...r,``,...i].join(`\r
`)+`\r
`}function x(e,t){let n=Object.fromEntries([`physics`,`imgui`,`audio`,`uielements`,`jsonserialize`].map(e=>[`com.unity.modules.`+e,`1.0.0`]));return t&&(n[`com.unity.cloud.gltfast`]=`6.10.3`),{"ProjectSettings/ProjectVersion.txt":`m_EditorVersion: 6000.0.23f1
`,"Packages/manifest.json":m({dependencies:n}),"Assets/Asterelle/Projet.json":m(e),"Assets/Asterelle/AsterelleLevel.cs":r,"Assets/Asterelle/AsterelleWalk.cs":i,"Assets/Editor/AsterelleImport.cs":a,...t?{"Assets/Asterelle/Decor.glb":t}:{}}}function S(e,t){return{"AsterelleGame.uproject":m({FileVersion:3,EngineAssociation:`5.6`,Category:`Jeu`,Description:e.title,Modules:[{Name:`AsterelleGame`,Type:`Runtime`,LoadingPhase:`Default`}],Plugins:[{Name:`PythonScriptPlugin`,Enabled:!0},{Name:`EditorScriptingUtilities`,Enabled:!0},...t?[{Name:`Interchange`,Enabled:!0}]:[]]}),"Config/DefaultEngine.ini":`[/Script/EngineSettings.GameMapsSettings]
EditorStartupMap=/Game/Asterelle/Jeu
GameDefaultMap=/Game/Asterelle/Jeu
GlobalDefaultGameMode=/Script/AsterelleGame.AsterelleGameMode

[/Script/UnrealEd.ProjectPackagingSettings]
+DirectoriesToAlwaysStageAsUFS=(Path="AsterelleData")
`,"Source/AsterelleGame.Target.cs":s,"Source/AsterelleGameEditor.Target.cs":c,"Source/AsterelleGame/AsterelleGame.Build.cs":o,"Source/AsterelleGame/AsterelleGameMode.h":l,"Source/AsterelleGame/AsterelleGameMode.cpp":u,"Content/Python/init_unreal.py":d,"Content/AsterelleData/Projet.json":m(e),...t?{"Content/AsterelleData/Decor.glb":t}:{}}}async function C(e,t,r,i){if(!Object.hasOwn(h,e))throw Error(`Choisis Unity ou Unreal Engine.`);if(!r.length&&!i)throw Error(`Ajoute un niveau ou une scène à exporter.`);let a=i?await n(i,{bakeTransforms:e===`unreal`}):null,o=y(t,r,i),s=e===`unity`?x(o,a):S(o,a);return s[`Lisez-moi.txt`]=`﻿`+b(t,e,o),s[`Source Asterelle.json`]=m({title:t,levels:r,scene:i}),{name:v(t,e),files:Object.fromEntries(Object.entries(s).map(([e,t])=>[e,p(t)]))}}var w=class{constructor({modal:e,show:t,bridge:n,get:r,notify:i}){Object.assign(this,{modal:e,show:t,bridge:n,get:r,notify:i})}open(n){let r=this.get(n),i=r.levels.length>0,a=!!r.scene;if(!i&&!a){this.show(`engine-project`,`Ouvrir dans un moteur de jeu`,`<p>Crée un niveau dans l’Atelier 2D ou ajoute un décor dans Scène 3D pour préparer un projet.</p>`,!1);return}this.show(`engine-project`,`Ouvrir dans un moteur de jeu`,`<form data-engine-project class="section-stack"><p>Choisis le moteur et le contenu du projet `+t(n.title)+`.</p><fieldset class="engine-choices"><legend>Moteur du jeu</legend>`+Object.entries(h).map(([e,n],r)=>`<label><input type="radio" name="engine" value="`+e+`"`+(r===0?` checked`:``)+`> <strong>`+t(n)+`</strong><small>`+t(_[e])+`</small></label>`).join(``)+`</fieldset><label class="field">Contenu<select name="content" aria-label="Contenu">`+(i?`<option value="level">`+g.level+` · `+r.levels.length+`</option>`:``)+(a?`<option value="scene">`+g.scene+`</option>`:``)+`</select></label><p class="small-copy" data-engine-info></p><p class="small-copy" role="status"></p><div class="dialog-actions"><button class="button `+(this.bridge.openEngineProject?``:`primary`)+`" type="submit" value="zip">Télécharger le projet ZIP</button>`+(this.bridge.openEngineProject?`<button class="button primary" type="submit" value="open">Créer et ouvrir le projet</button>`:``)+`</div></form>`);let o=this.modal.querySelector(`[data-engine-project]`),s=()=>{let e=o.elements.engine.value;o.querySelector(`[data-engine-info]`).textContent=(e===`unity`?`Ouvre le dossier exporté dans Unity Hub.`:`Ouvre AsterelleGame.uproject avec Unreal Engine et le compilateur C++ installé.`)+(o.elements.content.value===`level`?` Les déplacements, les obstacles, les interrupteurs, les cristaux et les sorties sont prêts à reprendre.`:` Le décor, le point de départ et l’éclairage sont repris pour explorer la scène.`)};o.addEventListener(`change`,s),s(),o.addEventListener(`submit`,async t=>{if(t.preventDefault(),this.busy)return;let{engine:i,content:a}=Object.fromEntries(new FormData(o)),s=t.submitter.value,c=[...o.querySelectorAll(`button[type=submit]`)],l=o.querySelector(`[role=status]`);this.busy=!0,c.forEach(e=>e.disabled=!0),l.textContent=`Préparation du projet `+h[i]+`…`;try{let t=this.get(n),c=await C(i,n.title,a===`level`?t.levels:[],a===`scene`?t.scene:null);if(!o.isConnected)return;if(s===`open`){let e=await this.bridge.openEngineProject(r.vault,n.path,i,c.name,c.files);l.textContent=e?e.opened?`Projet créé. Le moteur s’ouvre.`:`Projet créé dans `+e.path+`. Ajoute-le depuis le moteur.`:`Choix du dossier annulé.`}else{let t=e(Object.fromEntries(Object.entries(c.files).map(([e,t])=>[c.name+`/`+e,t])),{level:5});l.textContent=await this.bridge.exportFile(`zip`,c.name+`.zip`,t)?`Le ZIP du projet est prêt.`:`Export annulé.`}}catch(e){o.isConnected&&(l.textContent=e.message)}finally{this.busy=!1,c.forEach(e=>e.disabled=!1)}})}};export{w as EngineProjectStudio};