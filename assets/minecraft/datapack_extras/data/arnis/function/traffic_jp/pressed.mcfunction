# A player right-clicked some entity: perhaps the push button at a crossing.
advancement revoke @s only arnis:traffic_jp/press
execute as @e[type=interaction,tag=arnis.jp_button,distance=..8] if data entity @s interaction at @s run function arnis:traffic_jp/push
