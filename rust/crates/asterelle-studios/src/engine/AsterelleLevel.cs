using System;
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
                    "\n" + status + "\nFlèches · E Interagir · R Recommencer");
        }
    }
}
