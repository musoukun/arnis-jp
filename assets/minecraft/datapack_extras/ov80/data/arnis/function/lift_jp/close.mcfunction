# Someone in the doorway: wait for them.
function arnis:lift_jp/side
execute if score #l_back arnis matches 0 positioned ^ ^4.5 ^2 if entity @a[distance=..1.2,gamemode=!spectator] run return run scoreboard players set @s arnis.lift_t 20
execute if score #l_back arnis matches 1 positioned ^ ^4.5 ^-2 if entity @a[distance=..1.2,gamemode=!spectator] run return run scoreboard players set @s arnis.lift_t 20
execute if score #l_back arnis matches 0 run fill ^-0.5 ^5 ^2 ^0.5 ^7 ^2 minecraft:barrier replace #minecraft:air
execute if score #l_back arnis matches 1 run fill ^-0.5 ^5 ^-2 ^0.5 ^7 ^-2 minecraft:barrier replace #minecraft:air
execute as @e[type=block_display,tag=arnis.lift_leaf] if score @s arnis.lift = #l_id arnis run function arnis:lift_jp/leaf_shut
playsound minecraft:block.iron_door.close block @a ~ ~5 ~ 0.4 0.7
scoreboard players set @s arnis.lift_s 2
scoreboard players set @s arnis.lift_t 18
