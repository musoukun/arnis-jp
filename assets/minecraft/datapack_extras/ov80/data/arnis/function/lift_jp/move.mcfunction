scoreboard players add @s arnis.lift_t 1
execute store result score #l_y arnis run data get entity @s Pos[1] 10000
scoreboard players add #l_y arnis 45100
execute if score @s arnis.lift_d matches 1 run function arnis:lift_jp/up
execute if score @s arnis.lift_d matches -1 run function arnis:lift_jp/down
