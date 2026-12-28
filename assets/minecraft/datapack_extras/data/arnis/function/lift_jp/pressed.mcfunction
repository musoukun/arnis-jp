advancement revoke @s only arnis:lift_jp/press
execute as @e[type=interaction,tag=arnis.lift_button,distance=..8] if data entity @s interaction on target run tellraw @s {"text":"このエレベーターは Minecraft 1.21.6 以上で動きます。","color":"yellow"}
execute as @e[type=interaction,tag=arnis.lift_button,distance=..8] run data remove entity @s interaction
